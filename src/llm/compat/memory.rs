//! The models that worked, kept on disk.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::storage;

const MAX_WORKING: usize = 6;

/// The model in use, and others to fall back to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Memory {
    #[serde(skip)]
    path: PathBuf,
    pub(super) model: Option<String>,
    /// Models known to work, the latest first.
    pub(super) working: Vec<String>,
}

impl Memory {
    pub(super) fn open(path: PathBuf) -> Self {
        Self { path: path.clone(), ..storage::load(&path).unwrap_or_default() }
    }

    /// Uses `model` from now on; `others` worked too.
    pub(super) fn remember(&mut self, model: &str, others: &[String]) {
        let mut working = vec![model.to_owned()];
        for other in others.iter().chain(&self.working) {
            if !working.contains(other) {
                working.push(other.clone());
            }
        }
        working.truncate(MAX_WORKING);
        if self.model.as_deref() == Some(model) && self.working == working {
            return;
        }
        (self.model, self.working) = (Some(model.to_owned()), working);
        if let Err(error) = storage::save(&self.path, self) {
            log::warn!("couldn't save which models work: {error}");
        }
    }
}
