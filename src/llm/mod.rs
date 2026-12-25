//! AI providers: Anthropic (Claude), OpenAI-compatible cloud APIs, and model servers on
//! this Mac.
//!
//! Which one is used:
//! 1. `AIT_PROVIDER=<name>`, if set
//! 2. otherwise the one chosen with `ait use <name>`
//! 3. otherwise the first available: cloud keys first, then running local servers

mod anthropic;
mod choice;
mod compat;
mod keys;
mod registry;

use std::collections::HashSet;
use std::sync::{Arc, LazyLock, Mutex};

use regex::Regex;

use crate::Config;
use crate::text::{pattern, strip_control};
use anthropic::Anthropic;
use choice::Settings;
use compat::Compat;
use keys::KeyRing;
pub use keys::{KeySlot, SLOTS, owner, slot_of};

/// Reasoning models may start with their chain of thought; the terminal only wants the
/// answer.
static THINKING: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)<think>.*?</think>\s*"));

/// Why no model answered. The text is shown to the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// There is no key, or the local server isn't running.
    #[error("{0}")]
    NotSetUp(String),
    /// The provider was asked and couldn't answer.
    #[error("{0}")]
    Failed(String),
}

/// What a prompt is for; each may use its own model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    /// Explain a command.
    Explain,
    /// Turn plain English into a command.
    Generate,
    /// Explain a failure.
    Why,
    /// Finish the line being typed: frequent, so it uses a fast model and never waits long.
    Suggest,
}

/// One question for a model.
#[derive(Debug, Clone)]
pub struct Prompt {
    /// What the question is for.
    pub task: Task,
    /// How to answer.
    pub system: &'static str,
    /// The question.
    pub user: String,
    /// The longest answer that makes sense.
    pub max_tokens: u32,
}

/// What a model said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The answer, without reasoning or control characters.
    pub text: String,
    /// The model that gave it.
    pub model: String,
}

/// The providers that could be used now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Available {
    /// Providers there is a key for.
    pub keys: Vec<&'static str>,
    /// Local servers that are running, by the name people know.
    pub servers: Vec<&'static str>,
    /// Running servers without any model that can chat, and how to get one.
    pub without_models: Vec<String>,
}

/// Every provider, and which one is in use.
#[derive(Debug)]
pub struct Llm {
    config: Config,
    settings: Mutex<Settings>,
    keys: KeyRing,
    anthropic: Anthropic,
    providers: Vec<Compat>,
}

impl Llm {
    /// Sets up every provider from the environment, without contacting any.
    pub fn new(config: &Config) -> Self {
        let cloud = reqwest::Client::new();
        // Model servers at home are never behind a proxy.
        let local = reqwest::Client::builder().no_proxy().build().unwrap_or_default();
        let specs = registry::specs(&config.env);
        let saved = |name: &str| config.cache_dir.join(format!("{name}.json"));
        let providers = specs.into_iter().map(|spec| {
            let http = if spec.is_local_server() { &local } else { &cloud };
            let remembered = saved(spec.name);
            Compat::new(spec, &config.env, http.clone(), remembered)
        });
        Self {
            settings: Mutex::new(Settings::open(&config.cache_dir)),
            keys: KeyRing::new(&config.env),
            anthropic: Anthropic::new(&config.env, cloud.clone()),
            providers: providers.collect(),
            config: config.clone(),
        }
    }

    /// Asks the provider in use.
    ///
    /// # Errors
    /// When no provider is set up or none of its models answers.
    pub async fn complete(self: &Arc<Self>, prompt: Prompt) -> crate::Result<Answer> {
        let choice = self.choice().await?;
        let answer = match self.compat(choice.provider) {
            Some(provider) => provider.complete(&choice.key, &prompt).await?,
            None => self.anthropic.complete(&choice.key, &prompt).await?,
        };
        let text = strip_control(&THINKING.replace_all(&answer.text, ""));
        Ok(Answer { text: text.trim().to_owned(), model: answer.model })
    }

    /// `ait models`: tries the provider's models and keeps the fastest.
    ///
    /// # Errors
    /// When no provider is set up or it can't be reached.
    pub async fn probe(self: &Arc<Self>) -> crate::Result<String> {
        let choice = self.choice().await?;
        match self.compat(choice.provider) {
            Some(provider) => Ok(provider.probe(&choice.key).await?),
            None => Ok(self.anthropic.describe()),
        }
    }

    /// What `ait doctor` reports. This reads the Keychain and waits for local servers.
    pub async fn available(&self) -> Available {
        let saved = self.keys.all();
        let keys = SLOTS.iter().map(|slot| slot.provider).filter(|name| saved.contains_key(name));
        let mut found = Available { keys: keys.collect(), ..Available::default() };
        let mut addresses = HashSet::new();
        for provider in self.providers.iter().filter(|provider| provider.spec.is_running()) {
            // Some servers use the same port by default; only one of them can be there.
            if !addresses.insert(&provider.spec.base_url) {
                continue;
            }
            found.servers.push(provider.spec.label);
            if !provider.has_models().await {
                found.without_models.push(provider.spec.no_models());
            }
        }
        found
    }

    fn compat(&self, name: &str) -> Option<&Compat> {
        self.providers.iter().find(|provider| provider.spec.name == name)
    }
}

#[cfg(test)]
mod tests;
