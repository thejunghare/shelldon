//! Ghost suggestions: [`complete`] is instant and local, [`suggest`] asks the SI.
//!
//! A wrong suggestion is worse than none, so the SI's answer is checked against what was
//! typed and what exists on this Mac, and dropped when it doesn't hold up.

mod check;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::sync::watch;

use super::{context, prompts};
use crate::habits::Habits;
use crate::storage::DiskCache;
use crate::{App, Config, Result, privacy, project};

/// Raise this when the prompt or the checks change, so older suggestions aren't reused.
const VERSION: &str = "v2";
const MAX_CACHED: usize = 2000;
/// When to ask again about a line the SI had no good answer for.
const RETRY_AFTER: Duration = Duration::from_secs(600);
const MAX_UNANSWERED: usize = 500;

/// Suggestions given before, and the one being worked on.
#[derive(Debug)]
pub struct Suggestions {
    known: Mutex<DiskCache<String>>,
    unanswered: Mutex<HashMap<String, Instant>>,
    /// Counts requests; a newer one makes older ones give up.
    latest: watch::Sender<u64>,
}

impl Suggestions {
    /// Opens the ones kept on disk.
    pub fn open(config: &Config) -> Self {
        let mut known = DiskCache::open(config.cache_dir.join("suggest.json"), MAX_CACHED);
        known.retain(|key| key.starts_with(&format!("{VERSION}\0")));
        Self {
            known: Mutex::new(known),
            unanswered: Mutex::default(),
            latest: watch::Sender::new(0),
        }
    }

    fn known(&self, key: &str) -> Option<String> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).get(key).cloned()
    }

    fn remember(&self, key: String, suggestion: String) {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).put(key, suggestion);
    }

    fn was_unanswered(&self, key: &str) -> bool {
        let unanswered = self.unanswered.lock().unwrap_or_else(PoisonError::into_inner);
        unanswered.get(key).is_some_and(|asked| asked.elapsed() < RETRY_AFTER)
    }

    fn give_up_on(&self, key: String) {
        let mut unanswered = self.unanswered.lock().unwrap_or_else(PoisonError::into_inner);
        if unanswered.len() > MAX_UNANSWERED {
            unanswered.clear();
        }
        unanswered.insert(key, Instant::now());
    }

    /// Makes older requests give up, and completes when this one should.
    fn supersede(&self) -> impl Future<Output = ()> + use<> {
        self.latest.send_modify(|count| *count += 1);
        let mut newer = self.latest.subscribe();
        async move {
            // An error means the daemon is stopping.
            let _ = newer.changed().await;
        }
    }
}

/// An instant suggestion from this Mac alone.
///
/// # Errors
/// When the daemon is stopping.
pub async fn complete(app: &Arc<App>, typed: &str, cwd: &Path) -> Result<Option<String>> {
    if typed.contains('\n') {
        return Ok(None);
    }
    let (typed, cwd) = (typed.to_owned(), cwd.to_owned());
    app.blocking(move |app| crate::complete::complete(&typed, &cwd, &app.config.home)).await
}

/// The text to show after the cursor, from the SI.
///
/// # Errors
/// When no model answers.
pub async fn suggest(app: &Arc<App>, typed: &str, cwd: &Path) -> Result<Option<String>> {
    let is_long_enough = typed.trim().chars().count() > 1;
    if !is_long_enough || typed.contains('\n') || check::has_open_quote(typed) {
        return Ok(None);
    }
    if privacy::has_secret(typed) {
        return Ok(None); // never send lines holding secrets
    }
    let folder = cwd.to_owned();
    let place = app
        .blocking(move |app| {
            let home = &app.config.home;
            context::describe(&folder, home, &project::read(&folder, home, None))
        })
        .await?;
    let key = [VERSION, &place, typed].join("\0"); // the same words mean other things elsewhere
    if let Some(known) = app.suggestions.known(&key) {
        return if_it_holds_up(app, typed, known, cwd).await; // files may be gone by now
    }
    if app.suggestions.was_unanswered(&key) {
        return Ok(None);
    }

    let newer_request = app.suggestions.supersede();
    let folder = cwd.to_owned();
    let private = app.blocking(move |app| private_context(app, &folder)).await??;
    let question = app.llm.complete(prompts::suggest(typed, &(place + &private)));
    let answer = tokio::select! {
        answer = question => answer?,
        () = newer_request => return Ok(None), // you kept typing
    };
    let suggestion = match check::continuation(typed, &answer.text) {
        Some(rest) => if_it_holds_up(app, typed, rest, cwd).await?,
        None => None,
    };
    match &suggestion {
        Some(rest) => app.suggestions.remember(key, rest.clone()),
        None => app.suggestions.give_up_on(key),
    }
    Ok(suggestion)
}

async fn if_it_holds_up(
    app: &Arc<App>,
    typed: &str,
    rest: String,
    cwd: &Path,
) -> Result<Option<String>> {
    let (typed, cwd) = (typed.to_owned(), cwd.to_owned());
    let check =
        move |app: &App| check::holds_up(&typed, &rest, &cwd, &app.config.home).then_some(rest);
    app.blocking(check).await
}

/// File names and habits, which only go to a model on this Mac; empty for any other.
fn private_context(app: &App, cwd: &Path) -> Result<String> {
    if !app.llm.is_local()? {
        return Ok(String::new());
    }
    Ok(format!("\n{}{}", context::surroundings(cwd), usual_commands(&app.habits, cwd)))
}

fn usual_commands(habits: &Habits, cwd: &Path) -> String {
    let mut usual = habits.favourites_in(&cwd.to_string_lossy(), 2);
    if usual.is_empty() {
        usual = habits.favourites(5);
    }
    if usual.is_empty() {
        return String::new();
    }
    let usual: Vec<_> = usual.into_iter().take(8).map(|(command, _)| command).collect();
    format!("\nCommands they often use: {}", usual.join("; "))
}

#[cfg(test)]
mod tests;
