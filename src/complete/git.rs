//! What comes after `git`.

use std::path::Path;

use super::{first, only, subcommands};
use crate::shell::git::{self, Change};
use crate::{shell, text};

/// Text to show after the cursor on a line that starts with `git`.
pub fn complete(cwd: &Path, args: &[&str], current: &str) -> Option<String> {
    let Some((&subcommand, rest)) = args.split_first() else {
        return if current.is_empty() {
            Some(next_step(cwd).to_owned())
        } else {
            first(subcommands("git")?, current)
        };
    };
    if current.starts_with('-') {
        return None;
    }
    let names = rest.iter().filter(|word| !word.starts_with('-')).count();
    match (subcommand, rest) {
        ("commit", []) if current.is_empty() => Some("-m \"".to_owned()),
        ("switch" | "checkout" | "merge" | "rebase", []) => only(&other_branches(cwd), current),
        ("branch", ["-d" | "-D"]) if !current.is_empty() => first(&other_branches(cwd), current),
        ("push" | "pull", _) if names == 0 => only(&git::remotes(cwd), current),
        ("push" | "pull", _) if names == 1 => first(git::current_branch(cwd).as_slice(), current),
        ("add" | "diff" | "restore", _) => changed_file(cwd, subcommand, rest, current),
        _ => None,
    }
}

/// The step the repository is waiting for.
fn next_step(cwd: &Path) -> &'static str {
    let changes = git::changes(cwd);
    if changes.iter().any(Change::is_conflict) {
        "status" // look before doing anything
    } else if changes.iter().any(Change::is_staged) {
        "commit -m \""
    } else if !changes.is_empty() {
        "add ."
    } else if git::behind_and_ahead(cwd).is_some_and(|(_, ahead)| ahead > 0) {
        "push"
    } else {
        "status"
    }
}

fn other_branches(cwd: &Path) -> Vec<String> {
    let here = git::current_branch(cwd);
    let mut branches = git::branches(cwd);
    branches.retain(|branch| Some(branch) != here.as_ref());
    branches
}

fn changed_file(cwd: &Path, subcommand: &str, rest: &[&str], current: &str) -> Option<String> {
    let staged = rest.iter().any(|word| matches!(*word, "--staged" | "--cached"));
    let fits = match subcommand {
        "add" => Change::can_be_added,
        _ if staged => Change::is_staged,
        // Restoring throws changes away: the user picks.
        "restore" if current.is_empty() => return None,
        _ => Change::is_edited,
    };
    let mut files: Vec<_> =
        git::changes(cwd).into_iter().filter(fits).map(|change| change.path).collect();
    files.retain(|file| !rest.contains(&file.as_str()) && text::is_printable(file));
    if subcommand == "add" && current.is_empty() && rest.is_empty() && files.len() > 1 {
        return Some(".".to_owned());
    }
    only(&files, current).map(|rest| shell::escape(&rest).into_owned())
}
