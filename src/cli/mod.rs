//! The `ait` command.

mod args;
mod daemon;
mod doctor;
mod key;
mod menus;
mod update;

use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

use crate::client::Client;
use crate::protocol::{ERROR_PREFIX, Kind};
use crate::{Config, Env, client, menu};
use args::{Args, Task};

/// Lines of the log `ait log` shows.
const LOG_LINES: usize = 50;

/// Why a command stopped. An empty message means everything was said already.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct Failure(String);

impl Failure {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    fn silent() -> Self {
        Self(String::new())
    }
}

impl From<client::Error> for Failure {
    fn from(error: client::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

type Outcome<T = ()> = std::result::Result<T, Failure>;

/// Runs the command line of this process.
pub fn run() -> ExitCode {
    let args = Args::parse();
    let ait = Ait { config: Config::new(Env::from_process()) };
    let outcome = match args.task {
        Some(task) => ait.run(task),
        None => ait.start_screen(),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            if !failure.0.is_empty() {
                eprintln!("{failure}");
            }
            ExitCode::FAILURE
        }
    }
}

struct Ait {
    config: Config,
}

impl Ait {
    fn run(&self, task: Task) -> Outcome {
        match task {
            Task::Start => self.start(),
            Task::Stop => self.stop(),
            Task::Restart => self.restart(),
            Task::Status => self.show(Kind::Ping, ""),
            Task::Key { provider } => self.save_key(provider.as_deref()),
            Task::Use { provider } => self.switch_provider(provider),
            Task::Models => self.show(Kind::Models, ""),
            Task::Explain { command } => {
                self.show(Kind::Explain { columns: self.columns() }, &command.join(" "))
            }
            Task::Here => {
                let venv = self.config.env.get("VIRTUAL_ENV").unwrap_or_default();
                self.show(Kind::Here { columns: self.columns() }, venv)
            }
            Task::Me => self.show(Kind::Me { columns: self.columns() }, ""),
            Task::Forget => self.forget(),
            Task::Log => self.log(),
            Task::Doctor => doctor::run(&self.config),
            Task::Update => update::run(&self.root()?),
            Task::Why | Task::Suggest { .. } => Err(Failure::new(
                "This needs the shell plugin, which isn't loaded here. Run: ait doctor",
            )),
            Task::Daemon { foreground } => crate::daemon::run(self.config.clone(), foreground)
                .map_err(|e| Failure(e.to_string())),
            Task::Refresh => Ok(self.client().refresh()?),
            Task::Request { kind, start } => self.relay(&kind, start),
            Task::Menu { menu } => self.menu(menu),
        }
    }

    /// `ait` alone: a menu of what it can do.
    fn start_screen(&self) -> Outcome {
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
            return Err(Failure::new(args::usage()));
        }
        let Some(choice) = self.choose_action()? else { return Ok(()) };
        self.run(Args::parse_from(["ait", &choice]).task.unwrap_or(Task::Status))
    }

    /// Asks the daemon, starting it if needed, and prints the answer.
    fn show(&self, kind: Kind, payload: &str) -> Outcome {
        println!("{}", self.ask(kind, payload)?);
        Ok(())
    }

    fn ask(&self, kind: Kind, payload: &str) -> Outcome<String> {
        let client = self.client();
        client.start()?;
        Ok(client.request(kind, payload)?)
    }

    /// Passes a request from a shell plugin on as it is, with the payload from standard
    /// input. Errors go to standard output too, marked, because that's what plugins read.
    fn relay(&self, kind: &str, start: bool) -> Outcome {
        let answer = || -> Outcome<String> {
            let kind = kind.parse().map_err(|error: crate::Error| Failure(error.to_string()))?;
            let mut payload = String::new();
            let mut input = std::io::stdin();
            if !input.is_terminal() {
                let mut bytes = Vec::new();
                input.read_to_end(&mut bytes)?;
                payload = String::from_utf8_lossy(&bytes).into_owned();
            }
            if start {
                self.ask(kind, &payload)
            } else {
                Ok(self.client().request(kind, &payload)?)
            }
        };
        let (text, outcome) = match answer() {
            Ok(text) => (text, Ok(())),
            Err(failure) => (format!("{ERROR_PREFIX}{failure}"), Err(Failure::silent())),
        };
        std::io::stdout().write_all(text.as_bytes())?;
        outcome
    }

    fn forget(&self) -> Outcome {
        print!("Delete everything Shelldon learned about how you use the terminal? y/n ");
        std::io::stdout().flush()?;
        let key = menu::read_key()?;
        println!();
        if matches!(key, menu::Key::Char('y' | 'Y')) {
            return self.show(Kind::Forget, "");
        }
        println!("Kept.");
        Ok(())
    }

    fn log(&self) -> Outcome {
        let path = &self.config.log_file;
        let bytes = std::fs::read(path)
            .map_err(|_| Failure(format!("There is no log yet at {}", path.display())))?;
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<_> = text.lines().collect();
        for line in &lines[lines.len().saturating_sub(LOG_LINES)..] {
            println!("{line}");
        }
        Ok(())
    }

    fn client(&self) -> Client<'_> {
        Client::new(&self.config)
    }

    /// How wide answers may be.
    fn columns(&self) -> usize {
        let given = self.config.env.get("COLUMNS").and_then(|columns| columns.parse().ok());
        given.or_else(menu::columns).unwrap_or(80)
    }

    /// The folder Shelldon is installed in: this program is at `target/release/ait` in it.
    fn root(&self) -> Outcome<PathBuf> {
        root().ok_or_else(|| Failure::new("Can't find the folder Shelldon is installed in."))
    }
}

/// The folder that holds the shell plugins, above this program.
fn root() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?.canonicalize().ok()?;
    let is_root = |folder: &&std::path::Path| folder.join("plugin/ai-terminal.zsh").is_file();
    program.ancestors().find(is_root).map(std::path::Path::to_owned)
}
