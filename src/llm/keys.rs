//! API keys, from the environment or the macOS Keychain. Local servers need none.

use std::collections::HashMap;
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::{Env, shell};

/// Reading the Keychain costs a process per provider, so keys are kept this long.
const KEPT_FOR: Duration = Duration::from_secs(60);
const KEYCHAIN_LIMIT: Duration = Duration::from_secs(5);

/// Where a provider's key is kept.
#[derive(Debug, PartialEq, Eq)]
pub struct KeySlot {
    /// The provider.
    pub provider: &'static str,
    /// Its environment variable.
    pub variable: &'static str,
    /// Its name in the Keychain.
    pub service: &'static str,
    /// What its keys start with, if that tells them apart.
    pub prefix: Option<&'static str>,
}

const fn slot(
    provider: &'static str,
    variable: &'static str,
    service: &'static str,
    prefix: Option<&'static str>,
) -> KeySlot {
    KeySlot { provider, variable, service, prefix }
}

/// Every provider that needs a key.
pub const SLOTS: [KeySlot; 8] = [
    slot("anthropic", "ANTHROPIC_API_KEY", "ai-terminal", Some("sk-ant-")),
    slot("openrouter", "OPENROUTER_API_KEY", "ai-terminal-openrouter", Some("sk-or-")),
    slot("groq", "GROQ_API_KEY", "ai-terminal-groq", Some("gsk_")),
    slot("cerebras", "CEREBRAS_API_KEY", "ai-terminal-cerebras", Some("csk-")),
    slot("gemini", "GEMINI_API_KEY", "ai-terminal-gemini", Some("AIza")),
    slot("together", "TOGETHER_API_KEY", "ai-terminal-together", None),
    slot("fireworks", "FIREWORKS_API_KEY", "ai-terminal-fireworks", Some("fw_")),
    slot("nvidia", "NVIDIA_API_KEY", "ai-terminal-nvidia", Some("nvapi-")),
];

/// Where a provider's key is kept, or `None` when it needs no key.
pub fn slot_of(provider: &str) -> Option<&'static KeySlot> {
    SLOTS.iter().find(|slot| slot.provider == provider)
}

/// The provider a key belongs to, by how it starts.
pub fn owner(key: &str) -> Option<&'static KeySlot> {
    SLOTS.iter().find(|slot| slot.prefix.is_some_and(|prefix| key.starts_with(prefix)))
}

/// Provider → key.
pub(super) type Keys = HashMap<&'static str, String>;

/// Finds keys, and remembers them for a minute.
#[derive(Debug)]
pub(super) struct KeyRing {
    env: Env,
    found: Mutex<Option<(Instant, Keys)>>,
}

impl KeyRing {
    pub(super) fn new(env: &Env) -> Self {
        Self { env: env.clone(), found: Mutex::new(None) }
    }

    /// Every key there is. This may start programs, so it doesn't belong on the async
    /// runtime.
    pub(super) fn all(&self) -> Keys {
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((when, keys)) = found.as_ref()
            && when.elapsed() < KEPT_FOR
        {
            return keys.clone();
        }
        let mut keys = Keys::new();
        for slot in &SLOTS {
            if let Some(key) = self.read(slot) {
                // How a key starts says more than the slot it was saved in.
                let provider = owner(&key).unwrap_or(slot).provider;
                keys.entry(provider).or_insert(key);
            }
        }
        *found = Some((Instant::now(), keys.clone()));
        keys
    }

    fn read(&self, slot: &KeySlot) -> Option<String> {
        if let Some(key) = self.env.get(slot.variable) {
            return Some(key.to_owned());
        }
        if self.env.get("AIT_KEYCHAIN") == Some("0") {
            return None; // tests must not depend on what you have saved
        }
        let mut security = Command::new("security");
        security.args(["find-generic-password", "-s", slot.service, "-w"]);
        let key = shell::output(&mut security, KEYCHAIN_LIMIT)?;
        Some(key.trim().to_owned()).filter(|key| !key.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_belong_to_the_provider_they_start_like() {
        for (key, provider) in [
            ("sk-ant-x", Some("anthropic")),
            ("sk-or-v1-x", Some("openrouter")),
            ("gsk_x", Some("groq")),
            ("csk-x", Some("cerebras")),
            ("AIzaX", Some("gemini")),
            ("fw_x", Some("fireworks")),
            ("nvapi-x", Some("nvidia")),
            ("0123abcd", None),
        ] {
            assert_eq!(owner(key).map(|slot| slot.provider), provider, "{key}");
        }
    }

    #[test]
    fn a_key_in_the_wrong_slot_still_works() {
        let ring = KeyRing::new(&Env::from([
            ("AIT_KEYCHAIN", "0"),
            ("ANTHROPIC_API_KEY", "nvapi-abc"),
            ("TOGETHER_API_KEY", "0123"),
        ]));
        let keys = ring.all();
        assert_eq!(keys.get("nvidia").map(String::as_str), Some("nvapi-abc"));
        assert_eq!(keys.get("together").map(String::as_str), Some("0123"));
        assert_eq!(keys.len(), 2);
    }
}
