//! A server that speaks the OpenAI chat API, so tests go through the real HTTP code.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::{Value, json};

use super::Folder;
use crate::{App, Config, Env};

/// What the server received.
#[derive(Debug, Clone)]
pub struct Asked {
    pub path: String,
    pub authorization: Option<String>,
    pub body: Value,
}

impl Asked {
    /// The model that was asked; empty for a request without one.
    pub fn model(&self) -> &str {
        self.body["model"].as_str().unwrap_or_default()
    }
}

/// What the server does about it.
pub enum Reply {
    /// Answers with this status and body.
    Json(u16, Value),
    /// Keeps the caller waiting.
    Never,
}

impl Reply {
    /// A chat answer.
    pub fn saying(text: &str) -> Self {
        Self::Json(200, json!({"choices": [{"message": {"content": text}}]}))
    }

    /// A list of models.
    pub fn models(ids: &[&str]) -> Self {
        let models: Vec<_> = ids.iter().map(|id| json!({"id": id})).collect();
        Self::Json(200, json!({"data": models}))
    }
}

type Handler = dyn Fn(&Asked) -> Reply + Send + Sync;

/// The server, and a home folder for whoever uses it.
pub struct FakeModel {
    pub url: String,
    pub home: Folder,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl FakeModel {
    /// A server with one model that always says the same.
    pub fn saying(text: &str) -> Self {
        let text = text.to_owned();
        Self::new(move |_| Reply::saying(&text))
    }

    /// A server with one model that answers chats with `chat`.
    pub fn new(chat: impl Fn(&Asked) -> Reply + Send + Sync + 'static) -> Self {
        Self::serving(move |asked| match asked.path.ends_with("/models") {
            true => Reply::models(&["test-model"]),
            false => chat(asked),
        })
    }

    /// A server that answers everything with `handler`.
    pub fn serving(handler: impl Fn(&Asked) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (log, handler): (_, Arc<Handler>) = (Arc::clone(&asked), Arc::new(handler));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (log, handler) = (Arc::clone(&log), Arc::clone(&handler));
                thread::spawn(move || answer(stream, &log, &*handler));
            }
        });
        Self { url, home: Folder::new(), asked }
    }

    /// Every chat request so far.
    pub fn chats(&self) -> Vec<Asked> {
        let asked = self.asked.lock().unwrap();
        asked.iter().filter(|asked| asked.path.ends_with("/chat/completions")).cloned().collect()
    }

    /// What was asked in each chat.
    pub fn questions(&self) -> Vec<String> {
        let question =
            |asked: Asked| asked.body["messages"][1]["content"].as_str().unwrap().to_owned();
        self.chats().into_iter().map(question).collect()
    }

    /// Settings with this server's home folder, no colours and no Keychain.
    pub fn config(&self, vars: &[(&str, &str)]) -> Config {
        let base = [
            ("HOME", self.home.path().to_str().unwrap()),
            ("PATH", "/usr/bin:/bin"),
            ("NO_COLOR", "1"),
            ("AIT_KEYCHAIN", "0"),
        ];
        Config::new(base.iter().chain(vars).copied().collect::<Env>())
    }
}

/// Shelldon talking to `model`, as a server on this Mac or as a cloud provider.
pub fn app_with(model: &FakeModel, local: bool) -> Arc<App> {
    App::new(if local {
        model.config(&[("AIT_PROVIDER", "ollama"), ("AIT_OLLAMA_URL", &model.url)])
    } else {
        model.config(&[
            ("AIT_PROVIDER", "groq"),
            ("GROQ_API_KEY", "gsk_test"),
            ("AIT_GROQ_BASE_URL", &model.url),
        ])
    })
}

fn answer(stream: TcpStream, log: &Mutex<Vec<Asked>>, handler: &Handler) {
    let Some(asked) = read(&stream) else { return }; // just looking whether it's there
    let reply = handler(&asked);
    log.lock().unwrap().push(asked);
    match reply {
        Reply::Json(status, body) => {
            let body = body.to_string();
            let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}", body.len());
            let _ = write!(&stream, "{head}\r\nConnection: close\r\n\r\n{body}");
        }
        Reply::Never => {
            let _ = (&stream).read(&mut [0]); // until the caller gives up
        }
    }
}

fn read(stream: &TcpStream) -> Option<Asked> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let path = line.split_whitespace().nth(1)?.to_owned();
    let (mut authorization, mut length) = (None, 0);
    loop {
        line.clear();
        reader.read_line(&mut line).ok()?;
        let Some((name, value)) = line.trim().split_once(": ") else { break };
        match name.to_lowercase().as_str() {
            "authorization" => authorization = Some(value.to_owned()),
            "content-length" => length = value.parse().ok()?,
            _ => {}
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some(Asked { path, authorization, body: serde_json::from_slice(&body).unwrap_or_default() })
}
