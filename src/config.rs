//! Where Shelldon keeps its files, and the settings it reads from the environment.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use crate::text::Theme;

/// Environment variables, read once. Passing them around instead of reading the process's
/// own lets tests run side by side with different settings.
#[derive(Debug, Clone, Default)]
pub struct Env(HashMap<String, String>);

impl Env {
    /// The variables of this process.
    pub fn from_process() -> Self {
        Self(
            std::env::vars_os()
                .filter_map(|(name, value)| {
                    Some((name.into_string().ok()?, value.into_string().ok()?))
                })
                .collect(),
        )
    }

    /// The value of a variable, or `None` when it is unset or empty.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str).filter(|value| !value.is_empty())
    }

    /// Whether a variable is set, even to nothing (the rule for `NO_COLOR`).
    pub fn is_set(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// A number of seconds, or `default` when unset or not a number.
    pub fn seconds(&self, name: &str, default: f64) -> Duration {
        let given = self.get(name).and_then(|value| value.parse::<f64>().ok());
        let usable = given.and_then(|seconds| Duration::try_from_secs_f64(seconds).ok());
        usable.unwrap_or_else(|| Duration::from_secs_f64(default))
    }
}

impl<const N: usize> From<[(&str, &str); N]> for Env {
    fn from(vars: [(&str, &str); N]) -> Self {
        vars.into_iter().collect()
    }
}

impl<'a> FromIterator<(&'a str, &'a str)> for Env {
    fn from_iter<I: IntoIterator<Item = (&'a str, &'a str)>>(vars: I) -> Self {
        Self(vars.into_iter().map(|(name, value)| (name.to_owned(), value.to_owned())).collect())
    }
}

/// Paths and settings shared by the daemon, the client and the `ait` command.
#[derive(Debug, Clone)]
pub struct Config {
    /// The environment the settings came from.
    pub env: Env,
    /// Your home folder.
    pub home: PathBuf,
    /// Remembered answers, settings and habits.
    pub cache_dir: PathBuf,
    /// The socket the daemon listens on.
    pub socket: PathBuf,
    /// The daemon's log.
    pub log_file: PathBuf,
}

impl Config {
    /// Works out every path from the environment.
    pub fn new(env: Env) -> Self {
        let home = PathBuf::from(env.get("HOME").unwrap_or("/"));
        let socket =
            env.get("AIT_SOCK").map_or_else(|| home.join(".ai-terminal.sock"), PathBuf::from);
        Self {
            cache_dir: home.join(".cache/ai-terminal"),
            log_file: home.join("Library/Logs/ai-terminal.log"),
            socket,
            home,
            env,
        }
    }

    /// The file next to the socket that holds the daemon's process id.
    pub fn pid_file(&self) -> PathBuf {
        self.beside_socket("pid")
    }

    /// The file next to the socket that the running daemon keeps locked.
    pub fn lock_file(&self) -> PathBuf {
        self.beside_socket("lock")
    }

    /// Colours, unless `NO_COLOR` is set.
    pub fn theme(&self) -> Theme {
        Theme::new(!self.env.is_set("NO_COLOR"))
    }

    fn beside_socket(&self, extension: &str) -> PathBuf {
        let mut path = self.socket.clone().into_os_string();
        path.push(".");
        path.push(extension);
        path.into()
    }
}
