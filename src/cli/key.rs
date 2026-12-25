//! `ait key`: saves an API key in the macOS Keychain.

use std::process::Command;

use super::{Ait, Failure, Outcome};
use crate::llm::{KeySlot, SLOTS, owner, slot_of};

const PROMPT: &str = "API key (provider is detected from it; for Together run: ait key together): ";

impl Ait {
    /// Asks for a key and saves it. `provider` only matters for keys that don't show whose
    /// they are.
    pub(super) fn save_key(&self, provider: Option<&str>) -> Outcome {
        let slot = match provider {
            Some(name) => slot_of(name).ok_or_else(|| {
                let names = SLOTS.map(|slot| slot.provider).join("|");
                Failure(format!("usage: ait key [{names}]\nLocal servers need no key."))
            })?,
            None => &SLOTS[0],
        };
        let key = rpassword::prompt_password(PROMPT)?;
        let key = key.trim();
        if key.is_empty() {
            return Err(Failure::new("No key entered."));
        }
        let slot = owner(key).unwrap_or(slot);
        self.store_key(slot, key)?;
        println!("Saved {} key to Keychain (service: {}).", slot.provider, slot.service);
        self.client().stop(); // it starts again by itself, with the new key
        Ok(())
    }

    fn store_key(&self, slot: &KeySlot, key: &str) -> Outcome {
        let user = self.config.env.get("USER").unwrap_or_default();
        let saved = Command::new("security")
            .args(["add-generic-password", "-U", "-s", slot.service, "-a", user, "-w", key])
            .status()?;
        if saved.success() {
            Ok(())
        } else {
            Err(Failure::new("The Keychain didn't take the key."))
        }
    }
}
