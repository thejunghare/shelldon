//! Learns how you use the terminal: what you run, where, and what comes after what.
//!
//! Kept in one private file on this Mac (`~/.cache/ai-terminal/habits.json`) and never sent
//! to a cloud provider. Lines holding secrets, lines starting with a space and commands that
//! failed are not learned. `ait forget` deletes it; `AIT_LEARN=0` stops it.

mod history;
mod page;
mod record;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

pub use page::page;
use record::Record;
pub use record::Summary;

use crate::{Env, privacy, storage, text};

/// Too common to mean anything: never predicted, and looked through when pairing commands.
const NOISE: [&str; 12] =
    ["clear", "ls", "ll", "la", "pwd", "exit", "history", "cls", "ls -la", "ls -l", "ls -a", "cd"];
const LONGEST: usize = 300;

/// Whether a command is too common to say anything about you.
pub fn is_noise(command: &str) -> bool {
    NOISE.contains(&command)
}

/// Whether a command may be remembered at all.
fn is_worth_learning(command: &str) -> bool {
    let first = command.split_whitespace().next();
    first.is_some_and(|first| !matches!(first, "ait" | "why"))
        && !command.starts_with([' ', '#'])
        && command.chars().count() <= LONGEST
        && text::is_printable(command)
        && !privacy::has_secret(command)
}

/// One command that was just run.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ran<'a> {
    /// The command line.
    pub command: &'a str,
    /// Its exit status, as the shell reported it.
    pub status: &'a str,
    /// The folder it ran in.
    pub folder: &'a str,
    /// The command before it.
    pub before: &'a str,
}

/// A command and how often it was used.
pub type Count = (String, u64);

/// What was learned, shared by every request.
#[derive(Debug)]
pub struct Habits {
    path: PathBuf,
    record: Mutex<Record>,
}

impl Habits {
    /// Opens the file in `cache_dir`; a missing or damaged one starts afresh.
    pub fn open(cache_dir: &Path) -> Self {
        let path = cache_dir.join("habits.json");
        let record = storage::load(&path).unwrap_or_else(|| Record::new(now()));
        Self { path, record: Mutex::new(record) }
    }

    /// Remembers one command that was just run.
    pub fn learn(&self, ran: Ran<'_>) {
        let command = ran.command.trim_end();
        // Stopping something with Ctrl+C isn't a failure.
        if !matches!(ran.status, "0" | "130") || !is_worth_learning(command) {
            return;
        }
        let before = ran.before.trim_end();
        let before = if is_noise(before) || !is_worth_learning(before) { "" } else { before };
        let mut record = self.lock();
        record.count(command, ran.folder, before, now());
        self.save(&mut record);
    }

    /// Starts from the shell history you already have, once.
    pub fn import_history(&self, file: &Path, env: &Env) {
        let mut record = self.lock();
        if record.imported {
            return;
        }
        record.imported = true;
        history::import(file, env, &mut record);
        self.save(&mut record);
    }

    /// Deletes everything. The history isn't imported again: forgotten means forgotten.
    pub fn forget(&self) {
        let mut record = self.lock();
        *record = Record::new(now());
        record.imported = true;
        self.save(&mut record);
    }

    /// What usually follows `command`, likeliest first; what you do in `folder` counts more.
    pub fn after(&self, command: &str, folder: &str) -> Vec<Count> {
        self.lock().after(command, folder)
    }

    /// Commands you ran at least `least` times in `folder`, most used first.
    pub fn favourites_in(&self, folder: &str, least: u64) -> Vec<Count> {
        self.lock().favourites_in(folder, least)
    }

    /// Commands you ran at least `least` times anywhere, most used first.
    pub fn favourites(&self, least: u64) -> Vec<Count> {
        self.lock().favourites(least)
    }

    /// Up to `limit` commands and how often you used them, newest first.
    pub fn recent(&self, limit: usize) -> Vec<Count> {
        self.lock().recent(limit)
    }

    /// Numbers for `ait me`.
    pub fn summary(&self) -> Summary {
        self.lock().summary()
    }

    fn lock(&self) -> MutexGuard<'_, Record> {
        // Counts are never left half-changed, so they're fine to use after a panic.
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, record: &mut Record) {
        record.trim();
        if let Err(error) = storage::save(&self.path, record) {
            log::warn!("couldn't save what was learned: {error}"); // a bonus: never fail over it
        }
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

#[cfg(test)]
mod tests;
