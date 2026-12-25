//! Suggestions worked out on this Mac, without a model: git branches and changed files,
//! folders, package.json scripts, Makefile targets, subcommands.
//!
//! These are instant and only ever offer things that exist, so they are tried before the
//! SI. Everything here only reads, and nothing is sent anywhere.

mod files;
mod git;
mod line;
mod sources;
mod subcommands;

use std::path::Path;

use files::Wanted;
pub use line::{Line, has_shell_syntax, is_separator};
pub use sources::scripts;
pub use subcommands::{is_subcommand, subcommands};

/// Commands that take any file, wherever it stands on the line.
const ANY_FILE: [&str; 19] = [
    "cat", "less", "head", "tail", "open", "code", "vim", "vi", "nvim", "nano", "ls", "bat", "wc",
    "file", "stat", "du", "cp", "mv", "tree",
];

/// Text to show after the cursor, or `None` when nothing local fits.
pub fn complete(typed: &str, cwd: &Path, home: &Path) -> Option<String> {
    let Line { words, current } = Line::parse(typed)?;
    let (&command, args) = words.split_first()?; // None: still typing the command's name
    let here = files::Folder { cwd, home };

    match (command, args) {
        ("git", _) => return git::complete(cwd, args, current),
        ("npm" | "pnpm" | "yarn" | "bun", ["run"]) => return first(&scripts(cwd), current),
        ("make", []) => return only(&sources::make_targets(cwd), current),
        ("ssh", []) => return only(&sources::ssh_hosts(home), current),
        ("ollama", ["run" | "show" | "stop"]) => {
            return first(&sources::ollama_models(home), current);
        }
        ("pip" | "pip3", ["install", "-r"]) => {
            return here.complete(current, Wanted::Ending(&[".txt"]));
        }
        _ => {}
    }
    if let Some(known) = subcommands(&words.join(" ")) {
        return if current.is_empty() { None } else { first(known, current) };
    }
    if current.starts_with('-') {
        return None;
    }
    match (command, args) {
        ("cd", []) => {
            here.complete(current, Wanted::Folders).or_else(|| read_ahead(&here, current))
        }
        ("pushd" | "rmdir", []) => here.complete(current, Wanted::Folders),
        ("source", []) if current.is_empty() => sources::virtual_env(cwd),
        (_, []) if let Some(endings) = files::endings_for(command) => {
            here.complete(current, Wanted::Ending(endings))
        }
        ("source", []) => here.complete(current, Wanted::Anything),
        _ if ANY_FILE.contains(&command) => here.complete(current, Wanted::Anything),
        _ => None,
    }
}

/// What to add to `current` to reach the first option that continues it.
fn first<S: AsRef<str>>(options: &[S], current: &str) -> Option<String> {
    let mut rests = options.iter().filter_map(|option| option.as_ref().strip_prefix(current));
    rests.find(|rest| !rest.is_empty()).map(str::to_owned)
}

/// Like [`first`], but with nothing typed yet, offers something only if there's no choice.
fn only<S: AsRef<str>>(options: &[S], current: &str) -> Option<String> {
    if current.is_empty() && options.len() != 1 { None } else { first(options, current) }
}

/// After `cd some-project`: what you'd do first in there.
fn read_ahead(here: &files::Folder<'_>, folder: &str) -> Option<String> {
    let there = crate::shell::absolute(folder, here.cwd, here.home);
    if folder.trim_matches(['.', '/']).is_empty() || !there.is_dir() {
        return None;
    }
    let project = crate::project::read(&there, here.home, None);
    project.steps.first().map(|step| format!(" && {}", step.command))
}

#[cfg(test)]
mod tests;
