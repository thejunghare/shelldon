//! The counts behind the habits, and the questions they answer.

use std::cmp::Reverse;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use super::{Count, is_noise};

pub(super) const MAX_COMMANDS: usize = 1500;
const MAX_FOLDERS: usize = 300;

type Counts = IndexMap<String, u64>;

/// Everything learned, as it is kept in the file.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Record {
    /// Command → times used, and when last (seconds since 1970).
    pub(super) commands: IndexMap<String, (u64, u64)>,
    /// Folder → command → times used there; the most recently used folder last.
    folders: IndexMap<String, Counts>,
    /// Command → the command after it → times.
    next: IndexMap<String, Counts>,
    since: u64,
    /// Whether the shell history was read.
    #[serde(default)]
    pub(super) imported: bool,
}

/// Numbers for `ait me`, each list with the largest first.
#[derive(Debug)]
pub struct Summary {
    /// Commands run.
    pub total: u64,
    /// The first words of commands.
    pub tools: Vec<Count>,
    /// Commands that follow each other.
    pub pairs: Vec<(String, String, u64)>,
    /// Commands run in each folder.
    pub folders: Vec<Count>,
}

impl Record {
    pub(super) fn new(since: u64) -> Self {
        Self { since, ..Self::default() }
    }

    /// Adds one use of `command`. Without a folder or a command before it, pass "".
    pub(super) fn count(&mut self, command: &str, folder: &str, before: &str, when: u64) {
        let (times, last) = self.commands.entry(command.to_owned()).or_default();
        *times += 1;
        *last = when.max(*last);
        if !folder.is_empty() {
            let mut here = self.folders.shift_remove(folder).unwrap_or_default();
            *here.entry(command.to_owned()).or_default() += 1;
            self.folders.insert(folder.to_owned(), here);
        }
        if !before.is_empty() && before != command && !is_noise(command) {
            let after = self.next.entry(before.to_owned()).or_default();
            *after.entry(command.to_owned()).or_default() += 1;
        }
    }

    /// Keeps the file a reasonable size: what's recent or frequent stays.
    pub(super) fn trim(&mut self) {
        if self.commands.len() > MAX_COMMANDS {
            let mut by_value: Vec<_> = self
                .commands
                .iter()
                .map(|(command, (times, last))| (*times > 2, *last, command.clone()))
                .collect();
            by_value.sort_by_key(|(often, last, _)| (*often, *last));
            let excess = by_value.len() - MAX_COMMANDS * 3 / 4;
            for (_, _, command) in by_value.into_iter().take(excess) {
                self.commands.swap_remove(&command);
                self.next.swap_remove(&command);
            }
        }
        while self.folders.len() > MAX_FOLDERS {
            self.folders.shift_remove_index(0);
        }
    }

    pub(super) fn after(&self, command: &str, folder: &str) -> Vec<Count> {
        let here = |next: &str| self.folders.get(folder).and_then(|counts| counts.get(next));
        let mut found = most_used(self.next.get(command).into_iter().flatten(), 2);
        found.sort_by_key(|(next, times)| {
            let times_here = here(next).copied().unwrap_or(0);
            Reverse(times + 2 * times_here.min(*times))
        });
        found
    }

    pub(super) fn favourites_in(&self, folder: &str, least: u64) -> Vec<Count> {
        most_used(self.folders.get(folder).into_iter().flatten(), least)
    }

    pub(super) fn favourites(&self, least: u64) -> Vec<Count> {
        most_used(self.commands.iter().map(|(command, (times, _))| (command, times)), least)
    }

    pub(super) fn recent(&self, limit: usize) -> Vec<Count> {
        let mut found: Vec<_> =
            self.commands.iter().rev().filter(|(command, _)| !is_noise(command)).collect();
        found.sort_by_key(|(_, (_, last))| Reverse(*last));
        found.iter().take(limit).map(|(command, (times, _))| ((*command).clone(), *times)).collect()
    }

    pub(super) fn summary(&self) -> Summary {
        let mut tools = Counts::new();
        for (command, (times, _)) in &self.commands {
            *tools.entry(first_word(command).to_owned()).or_default() += times;
        }
        let mut pairs: Vec<_> = self
            .next
            .iter()
            .filter(|(before, _)| !is_noise(first_word(before)))
            .flat_map(|(before, after)| after.iter().map(move |(next, n)| (before, next, *n)))
            .filter(|(_, _, times)| *times > 2)
            .map(|(before, next, times)| (before.clone(), next.clone(), times))
            .collect();
        pairs.sort_by_key(|(_, _, times)| Reverse(*times));
        let used = |(folder, counts): (&String, &Counts)| (folder.clone(), counts.values().sum());
        Summary {
            total: tools.values().sum(),
            tools: largest_first(tools.into_iter().collect()),
            pairs,
            folders: largest_first(self.folders.iter().map(used).collect()),
        }
    }
}

fn first_word(command: &str) -> &str {
    command.split_whitespace().next().unwrap_or_default()
}

/// Commands used at least `least` times that mean something, most used first.
fn most_used<'a>(counts: impl Iterator<Item = (&'a String, &'a u64)>, least: u64) -> Vec<Count> {
    let meaningful = counts.filter(|(command, times)| **times >= least && !is_noise(command));
    largest_first(meaningful.map(|(command, times)| (command.clone(), *times)).collect())
}

fn largest_first(mut counts: Vec<Count>) -> Vec<Count> {
    counts.sort_by_key(|(_, times)| Reverse(*times));
    counts
}
