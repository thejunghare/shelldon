//! `ait doctor`: checks every part of the setup and says how to fix what's wrong.

use std::fs;

use super::{Failure, Outcome, root};
use crate::Config;
use crate::client::Client;
use crate::llm::{Available, Llm};
use crate::protocol::Kind;
use crate::text::Theme;

const STARTUP_FILES: [&str; 5] = [".zshrc", ".bashrc", ".bash_profile", ".bash_login", ".profile"];

pub(super) fn run(config: &Config) -> Outcome {
    println!("Shelldon doctor\n");
    let mut report = Report { config, theme: config.theme(), problems: 0 };
    report.program();
    report.login_shell();
    report.startup_files();
    report.plugin();
    report.path();
    report.providers();
    report.daemon();
    println!();
    match report.problems {
        0 => println!("All good."),
        1 => println!("1 problem found."),
        count => println!("{count} problems found."),
    }
    if report.problems == 0 { Ok(()) } else { Err(Failure::silent()) }
}

struct Report<'a> {
    config: &'a Config,
    theme: Theme,
    problems: usize,
}

impl Report<'_> {
    fn good(&self, what: &str) {
        println!("  {} {what}", self.theme.good("✓"));
    }

    fn bad(&mut self, what: &str, fix: &str) {
        println!("  {} {what}\n      → {fix}", self.theme.warning("✗"));
        self.problems += 1;
    }

    fn program(&self) {
        let place = std::env::current_exe().map(|path| path.display().to_string());
        self.good(&format!("Shelldon {} ({})", crate::VERSION, place.unwrap_or_default()));
    }

    fn login_shell(&mut self) {
        let shell = self.config.env.get("SHELL").unwrap_or_default();
        match shell.rsplit('/').next().unwrap_or_default() {
            "zsh" => self.good("Login shell is zsh (all features)"),
            "bash" => {
                self.good("Login shell is bash (no ghost suggestions; Ctrl+E/Ctrl+G need bash 4+)")
            }
            other => self.bad(
                &format!("Login shell is {other}, which Shelldon doesn't support"),
                "chsh -s /bin/zsh",
            ),
        }
    }

    fn startup_files(&mut self) {
        let Some(root) = root() else {
            return self
                .bad("The shell plugins are missing", "clone Shelldon again and run install.sh");
        };
        let plugin = root.join("plugin/ai-terminal").display().to_string();
        let loads = |name: &&str| {
            fs::read_to_string(self.config.home.join(name)).is_ok_and(|text| text.contains(&plugin))
        };
        let found: Vec<_> =
            STARTUP_FILES.iter().copied().filter(loads).map(|name| format!("~/{name}")).collect();
        if found.is_empty() {
            let fix = format!("run: {}/install.sh", root.display());
            self.bad("Not in any shell startup file, so new tabs won't load it", &fix);
        } else {
            self.good(&format!("Loads automatically from {}", found.join(", ")));
        }
    }

    fn plugin(&mut self) {
        match self.config.env.get("SHELLDON_PLUGIN") {
            Some(shell) => self.good(&format!("Plugin is loaded in this terminal ({shell})")),
            None => self.bad(
                "Plugin isn't loaded in this terminal",
                "open a new tab (or: source ~/.zshrc)",
            ),
        }
    }

    fn path(&mut self) {
        let bin = self.config.home.join(".local/bin");
        let path = self.config.env.get("PATH").unwrap_or_default();
        if std::env::split_paths(path).any(|folder| folder == bin) {
            self.good("ait is on your PATH (~/.local/bin)");
        } else {
            self.bad("~/.local/bin isn't on your PATH", "open a new tab after install.sh");
        }
    }

    fn providers(&mut self) {
        let found = self.available();
        if !found.keys.is_empty() {
            self.good(&format!("API key found ({})", found.keys.join(", ")));
        }
        if !found.servers.is_empty() {
            self.good(&format!("Local model server running: {}", found.servers.join(", ")));
        }
        if found.keys.is_empty() && found.servers.is_empty() {
            let fix =
                "run: ait key   (or start a local server such as Ollama: brew install ollama)";
            self.bad("No AI provider set up", fix);
        }
        for message in found.without_models {
            self.bad("A local server has nothing to answer with", &message);
        }
    }

    fn available(&self) -> Available {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
        let look =
            |runtime: tokio::runtime::Runtime| runtime.block_on(Llm::new(self.config).available());
        runtime.map(look).unwrap_or_default()
    }

    fn daemon(&mut self) {
        let client = Client::new(self.config);
        match client.start().and_then(|()| client.request(Kind::Ping, "")) {
            Ok(pong) => self.good(&format!("Daemon answers: {pong}")),
            Err(error) => {
                self.bad(
                    &format!("Daemon doesn't answer: {error}"),
                    "run: ait restart, then ait log",
                );
            }
        }
    }
}
