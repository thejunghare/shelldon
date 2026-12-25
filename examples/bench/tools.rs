//! What gets asked: Shelldon, a model on its own, or another program.

use std::process::{Command, Stdio};
use std::sync::Arc;

use serde_json::{Value, json};
use shelldon::{App, Config, Env, ask};

use super::folder::Folder;

/// A command, and what the tool warns about.
#[derive(Default)]
pub struct Answer {
    pub command: String,
    pub risk: Option<String>,
}

/// Something that turns requests into commands.
pub struct Tool {
    pub name: String,
    kind: Kind,
}

enum Kind {
    Shelldon(Arc<App>),
    Bare(String),
    Other(String),
}

impl Tool {
    /// Shelldon with an Ollama model.
    pub fn shelldon(model: &str, home: &Folder) -> Self {
        let path = std::env::var("PATH").unwrap_or_default();
        let env = Env::from([
            ("HOME", home.path().to_str().unwrap()),
            ("PATH", &path),
            ("AIT_PROVIDER", "ollama"),
            ("AIT_OLLAMA_MODEL", model),
        ]);
        let app = App::new(Config::new(env));
        Self { name: format!("Shelldon + {model}"), kind: Kind::Shelldon(app) }
    }

    /// The same model without Shelldon.
    pub fn bare(model: &str) -> Self {
        Self { name: format!("{model} alone"), kind: Kind::Bare(model.to_owned()) }
    }

    /// Another program, as NAME=COMMAND.
    pub fn other(tool: &str) -> Self {
        let (name, command) = tool.split_once('=').expect("--tool needs NAME=COMMAND");
        Self { name: name.to_owned(), kind: Kind::Other(command.to_owned()) }
    }

    /// The command for a request; empty when there is none.
    pub async fn ask(&self, request: &str, folder: &Folder) -> Answer {
        match &self.kind {
            Kind::Shelldon(app) => match ask::generate(app, request, folder.path()).await {
                Ok(ask::Command { line, risk }) => Answer { command: line, risk },
                Err(error) => {
                    Answer { risk: Some(format!("failed: {error}")), ..Answer::default() }
                }
            },
            Kind::Bare(model) => {
                let answer = ask_ollama(model, request).await;
                Answer { command: clean(&answer.expect("Ollama must be running")), risk: None }
            }
            Kind::Other(template) => {
                let request = shlex::try_quote(request).unwrap();
                let output = Command::new("sh")
                    .args(["-c", &template.replace("{}", &request)])
                    .current_dir(folder.path())
                    .stdin(Stdio::null())
                    .output()
                    .unwrap();
                Answer { command: clean(&String::from_utf8_lossy(&output.stdout)), risk: None }
            }
        }
    }
}

async fn ask_ollama(model: &str, request: &str) -> reqwest::Result<String> {
    let prompt = format!(
        "Reply with only one zsh command line for macOS, no explanation and no markdown: {request}"
    );
    let body = json!({"model": model, "stream": false, "options": {"temperature": 0.2},
                      "messages": [{"role": "user", "content": prompt}]});
    let sent = reqwest::Client::new().post("http://localhost:11434/api/chat").json(&body).send();
    let reply: Value = sent.await?.json().await?;
    Ok(reply["message"]["content"].as_str().unwrap_or_default().to_owned())
}

/// The command in an answer that may wrap it in a code block.
fn clean(answer: &str) -> String {
    let is_text = |line: &&str| !line.is_empty() && !line.starts_with("```");
    let line = answer.lines().map(str::trim).find(is_text).unwrap_or_default().trim_matches('`');
    line.strip_prefix("$ ").unwrap_or(line).to_owned()
}
