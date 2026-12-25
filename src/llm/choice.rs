//! Which provider answers.

use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

use serde::{Deserialize, Serialize};

use super::keys::Keys;
use super::{Error, Llm};
use crate::protocol::FIELD;
use crate::storage;

const ANTHROPIC: &str = "anthropic";
/// The order `ait use auto` tries: keys first, then local servers. Only one of the servers
/// on port 8080 (llama.cpp, mlx-lm, llamafile, LocalAI) is tried; they're alike.
pub(super) const AUTO: [&str; 14] = [
    ANTHROPIC,
    "openrouter",
    "groq",
    "cerebras",
    "gemini",
    "together",
    "fireworks",
    "nvidia",
    "ollama",
    "lmstudio",
    "jan",
    "gpt4all",
    "exo",
    "llamacpp",
];

/// What `ait use` remembers.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct Settings {
    #[serde(skip)]
    path: PathBuf,
    provider: Option<String>,
}

impl Settings {
    pub(super) fn open(cache_dir: &Path) -> Self {
        let path = cache_dir.join("settings.json");
        Self { path: path.clone(), ..storage::load(&path).unwrap_or_default() }
    }

    fn choose(&mut self, provider: &str) {
        self.provider = Some(provider.to_owned());
        if let Err(error) = storage::save(&self.path, self) {
            log::warn!("couldn't save the choice of provider: {error}");
        }
    }
}

/// The provider in use, and its key (empty for a local server without one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Choice {
    pub(super) provider: &'static str,
    pub(super) key: String,
}

impl Llm {
    /// The provider to ask now.
    pub(super) async fn choice(self: &Arc<Self>) -> crate::Result<Choice> {
        let llm = Arc::clone(self);
        // Reads the Keychain and knocks on local ports.
        Ok(tokio::task::spawn_blocking(move || llm.choose()).await??)
    }

    fn choose(&self) -> Result<Choice, Error> {
        let keys = self.keys.all();
        let choice = |provider| Choice { provider, key: self.key_for(provider, &keys) };
        if let Some(wanted) = self.wanted() {
            let known = self.names().find(|name| **name == *wanted).ok_or_else(|| {
                Error::Failed(format!(
                    "Unknown provider '{wanted}'. Use one of: {}",
                    self.names().collect::<Vec<_>>().join(", ")
                ))
            })?;
            return if self.is_usable(known, &keys) {
                Ok(choice(known))
            } else {
                Err(self.not_ready(known))
            };
        }
        AUTO.into_iter().find(|name| self.is_usable(name, &keys)).map(choice).ok_or_else(|| {
            Error::NotSetUp(
                "No AI provider set up. Run `ait key` to save a cloud key, or start a local \
                 model server such as Ollama (brew install ollama)."
                    .to_owned(),
            )
        })
    }

    /// Whether requests go to a model server on this very Mac, not a machine on the network.
    ///
    /// # Errors
    /// When no provider is set up.
    pub fn is_local(&self) -> Result<bool, Error> {
        let choice = self.choose()?;
        Ok(self.compat(choice.provider).is_some_and(|provider| provider.spec.is_on_this_mac()))
    }

    /// The provider and model for `ait status`, or why none is usable.
    pub fn status(&self) -> String {
        let provider = match self.choose() {
            Ok(choice) => choice.provider,
            Err(error) => return format!("no provider: {error}"),
        };
        let model = match self.compat(provider) {
            Some(compat) => compat.preferred(super::Task::Explain),
            None => Some(self.anthropic.model(super::Task::Explain).to_owned()),
        };
        let model = model.unwrap_or_else(|| "picked on first use (run `ait models`)".to_owned());
        format!("{provider}, explain model {model}")
    }

    /// `ait use <provider>`: remembers which provider to use (auto = first available).
    ///
    /// # Errors
    /// When there is no such provider.
    pub fn switch_to(&self, provider: &str) -> crate::Result<String> {
        let provider = provider.trim().to_lowercase();
        let known = self.names().find(|name| **name == *provider);
        if known.is_none() && provider != "auto" {
            let names = self.names().collect::<Vec<_>>().join(", ");
            let message = format!("Unknown provider '{provider}'. Use one of: {names}, auto");
            return Err(crate::Error::Usage(message));
        }
        self.settings.lock().unwrap_or_else(PoisonError::into_inner).choose(&provider);

        let forced = self.config.env.get("AIT_PROVIDER");
        let note = forced
            .map(|name| format!("\nNote: AIT_PROVIDER={name} is set and takes priority."))
            .unwrap_or_default();
        Ok(match known {
            None => format!(
                "Using the first available provider: cloud keys first, then local servers.{note}"
            ),
            Some(name) if self.is_usable(name, &self.keys.all()) => {
                format!("Switched to {name}. Run `ait models` to pick its fastest model.{note}")
            }
            Some(name) => {
                format!(
                    "Switched to {name}, but it isn't ready yet: {}{note}",
                    self.not_ready(name)
                )
            }
        })
    }

    /// Lines of "provider, state, section" for the `ait use` menu, ready ones first.
    pub fn menu(&self) -> String {
        let keys = self.keys.all();
        let (ready, rest): (Vec<_>, Vec<_>) =
            self.names().partition(|name| self.is_usable(name, &keys));
        let line = |name: &str, state: &str, section: &str| {
            format!("{name}{FIELD}{state}{FIELD}{section}")
        };
        let state = |name: &str, local: &'static str, cloud: &'static str| {
            if self.compat(name).is_some_and(|p| p.spec.is_local_server()) { local } else { cloud }
        };
        let mut lines = vec![line("auto", "First available", "")];
        lines.extend(
            ready.iter().map(|n| line(n, state(n, "on this Mac", "key saved"), "Ready to use")),
        );
        lines.extend(
            rest.iter().map(|n| line(n, state(n, "not running", "needs a key"), "Needs setup")),
        );
        lines.join("\n")
    }

    /// The provider asked for in the environment or with `ait use`; `None` for automatic.
    fn wanted(&self) -> Option<String> {
        let settings = self.settings.lock().unwrap_or_else(PoisonError::into_inner);
        let wanted = self.config.env.get("AIT_PROVIDER").or(settings.provider.as_deref())?;
        Some(wanted.to_lowercase()).filter(|name| !name.is_empty() && name != "auto")
    }

    fn names(&self) -> impl Iterator<Item = &'static str> {
        [ANTHROPIC].into_iter().chain(self.providers.iter().map(|provider| provider.spec.name))
    }

    fn is_usable(&self, provider: &str, keys: &Keys) -> bool {
        keys.contains_key(provider)
            || self.compat(provider).is_some_and(|compat| compat.spec.is_running())
    }

    /// Local servers need no key, but some (Jan, LocalAI) can be given one.
    fn key_for(&self, provider: &str, keys: &Keys) -> String {
        let variable = format!("AIT_{}_API_KEY", provider.to_uppercase());
        let given = || self.config.env.get(&variable).map(str::to_owned);
        keys.get(provider).cloned().or_else(given).unwrap_or_default()
    }

    fn not_ready(&self, provider: &str) -> Error {
        let how = match self.compat(provider) {
            Some(compat) if compat.spec.is_local_server() => compat.spec.unreachable(""),
            _ => format!("No {provider} API key. Run `ait key`."),
        };
        Error::NotSetUp(how)
    }
}
