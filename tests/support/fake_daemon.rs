//! Answers the plugins with fixed replies.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::thread;
use std::time::Duration;

use shelldon::protocol::{Kind, Request};

/// Long enough for "Thinking…" and "Explaining…" to show.
const THINKING: Duration = Duration::from_millis(200);

/// Serves the socket until the test ends.
pub fn serve(socket: &Path) {
    let listener = UnixListener::bind(socket).unwrap();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || answer(stream));
        }
    });
}

fn answer(mut stream: UnixStream) {
    let mut bytes = Vec::new();
    let mut chunk = [0; 4096];
    while bytes.iter().filter(|byte| **byte == 0).count() < 3 {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(count) => bytes.extend_from_slice(&chunk[..count]),
        }
    }
    let _ = stream.write_all(reply(&Request::decode(&bytes).unwrap()).as_bytes());
}

fn reply(request: &Request) -> &'static str {
    let payload = request.payload.as_str();
    match request.kind {
        Kind::Ping => "pong build=99999999999", // newer than any real one
        Kind::Next if payload.split('\x1f').nth(3) == Some("1") => "\x1fPROJECT LINE",
        Kind::Next => "\x1f",
        Kind::Menu => "npm start\x1f9×\x1fOften\x1f\ngit status\x1f3×\x1fOften\x1f",
        Kind::Complete if payload == "git s" => "tatus",
        Kind::Explain { .. } => {
            thread::sleep(THINKING);
            "  EXPLANATION"
        }
        Kind::Why { .. } if payload.starts_with("1\x1ffalse\x1f") => "  DIAGNOSIS\x1eecho fixed",
        Kind::Why { .. } => "ERR: not what was expected",
        Kind::Generate if payload.contains("risky") => "echo gone\nDeletes things.",
        Kind::Generate => {
            thread::sleep(THINKING);
            "echo hello\n"
        }
        _ => "",
    }
}
