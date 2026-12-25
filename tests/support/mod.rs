//! Shared by the tests that run the real program and the real shells.
#![allow(dead_code, missing_docs, clippy::unwrap_used, clippy::expect_used)] // each test file uses a part

pub mod fake_daemon;
pub mod screen;
pub mod terminal;

use std::path::{Path, PathBuf};

/// The program under test.
pub const AIT: &str = env!("CARGO_BIN_EXE_ait");

/// The repository.
pub fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A throwaway home folder with a socket path short enough for macOS.
pub struct Home(tempfile::TempDir);

impl Home {
    pub fn new() -> Self {
        Self(tempfile::Builder::new().prefix("ait").tempdir_in("/tmp").unwrap())
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    pub fn socket(&self) -> PathBuf {
        self.path().join("s")
    }

    /// Everything the program and the plugins need, and nothing of yours.
    pub fn env(&self) -> Vec<(&'static str, String)> {
        vec![
            ("HOME", self.path().display().to_string()),
            ("PATH", std::env::var("PATH").unwrap()),
            ("TERM", "xterm-256color".into()),
            ("LANG", "en_US.UTF-8".into()),
            ("AIT_SOCK", self.socket().display().to_string()),
            ("AIT_BIN", AIT.into()),
            ("AIT_KEYCHAIN", "0".into()),
            ("AIT_PROVIDER", "ollama".into()),
            ("AIT_OLLAMA_URL", "http://127.0.0.1:9".into()), // nothing listens there
            ("BASH_SILENCE_DEPRECATION_WARNING", "1".into()),
        ]
    }
}
