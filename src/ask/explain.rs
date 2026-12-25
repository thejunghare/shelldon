//! What a command does, piece by piece.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use super::answer::Answer;
use super::{context, prompts};
use crate::storage::DiskCache;
use crate::{App, Config, Error, Result, privacy, project};

/// Raise this when the prompt changes, so answers in the old style aren't reused.
const PROMPT_VERSION: u32 = 2;
const MAX_CACHED: usize = 500;

/// Explanations given before.
#[derive(Debug)]
pub struct Explained(Mutex<DiskCache<(String, String)>>); // the answer and the model

impl Explained {
    /// Opens the ones kept on disk.
    pub fn open(config: &Config) -> Self {
        let path = config.cache_dir.join("explain.json");
        Self(Mutex::new(DiskCache::open(path, MAX_CACHED)))
    }

    fn get(&self, key: &str) -> Option<String> {
        let mut cache = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        cache.get(key).map(|(answer, _)| answer.clone())
    }

    fn put(&self, key: String, answer: String, model: String) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).put(key, (answer, model));
    }
}

/// An explanation laid out for a terminal `columns` wide.
///
/// # Errors
/// When there's nothing to explain, or no model answers.
pub async fn explain(app: &Arc<App>, command: &str, cwd: &Path, columns: usize) -> Result<String> {
    let command = privacy::redact(command.trim());
    if command.is_empty() {
        return Err(Error::usage("Nothing to explain. Type a command first."));
    }
    let key = format!("v{PROMPT_VERSION}:{command}");
    let raw = match app.explained.get(&key) {
        Some(raw) => raw,
        None => {
            let cwd = cwd.to_owned();
            let place = app
                .blocking(move |app| {
                    let home = &app.config.home;
                    context::describe(&cwd, home, &project::read(&cwd, home, None))
                })
                .await?;
            let answer = app.llm.complete(prompts::explain(&command, &place)).await?;
            app.explained.put(key, answer.text.clone(), answer.model);
            answer.text
        }
    };
    Ok(Answer::parse(&raw).render(app.config.theme(), columns))
}
