//! Reads the history file your shell already keeps.

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::record::Record;
use super::{is_noise, is_worth_learning};
use crate::text::pattern;
use crate::{Env, complete, shell};

/// Older lines than fit in this many bytes are left out.
const MAX_BYTES: usize = 2_000_000;
const BUILTINS: [&str; 8] = ["cd", "source", "export", "alias", "echo", "pushd", "popd", "."];

/// What zsh writes before a command with `EXTENDED_HISTORY`: ": 1700000000:0;".
static TIMESTAMP: LazyLock<Regex> = LazyLock::new(|| pattern(r"^: (\d+):\d+;"));

/// Counts every command in the file that looks like it worked.
pub(super) fn import(file: &Path, env: &Env, record: &mut Record) {
    let bytes = fs::read(file).unwrap_or_default();
    let recent = &bytes[bytes.len().saturating_sub(MAX_BYTES)..];
    let path = env.get("PATH").unwrap_or_default();
    let (mut before, mut continues) = (String::new(), false);
    for line in String::from_utf8_lossy(recent).lines() {
        let is_part = continues;
        continues = line.ends_with('\\');
        let stamp = TIMESTAMP.captures(line);
        let start = stamp.as_ref().map_or(0, |stamp| stamp[0].len());
        let command = line[start..].trim_end();
        let is_whole = !is_part && !continues && !command.contains('\u{fffd}');
        if !is_whole || !is_worth_learning(command) || !looks_right(command, path) {
            continue;
        }
        let when = stamp.and_then(|stamp| stamp[1].parse().ok()).unwrap_or(0);
        record.count(command, "", &before, when);
        if !is_noise(command) {
            command.clone_into(&mut before);
        }
    }
}

/// History has no exit codes, so leave out what can't have worked: typos.
fn looks_right(command: &str, path: &str) -> bool {
    let mut words = command.split_whitespace();
    match (words.next(), words.next()) {
        (Some("git"), Some(sub)) if !sub.starts_with('-') => complete::is_subcommand("git", sub),
        (Some(name), _) => BUILTINS.contains(&name) || shell::which(name, path).is_some(),
        _ => false,
    }
}
