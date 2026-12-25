//! What git says about a folder. Every command here only reads, and gives up quickly.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use super::{is_plain_name, output, paths};

const LIMIT: Duration = Duration::from_millis(500);

/// One changed file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    index: char,
    worktree: char,
    /// Where it is, seen from the folder that was asked about; folders end in `/`.
    pub path: String,
}

impl Change {
    /// Part of the next commit.
    pub fn is_staged(&self) -> bool {
        !matches!(self.index, ' ' | '?')
    }

    /// Holds something `git add` would add.
    pub fn can_be_added(&self) -> bool {
        self.worktree != ' '
    }

    /// Edited or deleted since it was last added.
    pub fn is_edited(&self) -> bool {
        matches!(self.worktree, 'M' | 'D')
    }

    /// Both sides of a merge changed it.
    pub fn is_conflict(&self) -> bool {
        matches!((self.index, self.worktree), ('U', _) | (_, 'U') | ('A', 'A') | ('D', 'D'))
    }
}

/// What a read-only git command prints, or `None` when it fails.
fn read(cwd: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new("git");
    output(command.args(["--no-optional-locks", "-C"]).arg(cwd).args(args), LIMIT)
}

/// The lines a read-only git command prints; none when it fails.
fn lines(cwd: &Path, args: &[&str]) -> Vec<String> {
    read(cwd, args).unwrap_or_default().lines().map(str::to_owned).collect()
}

/// Local branches, most recently used first.
pub fn branches(cwd: &Path) -> Vec<String> {
    let args = ["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/heads"];
    let mut found = lines(cwd, &args);
    found.retain(|branch| is_plain_name(branch));
    found
}

/// The branch you're on; `None` outside a repository or on no branch.
pub fn current_branch(cwd: &Path) -> Option<String> {
    lines(cwd, &["branch", "--show-current"]).into_iter().find(|branch| is_plain_name(branch))
}

/// Names of the remotes.
pub fn remotes(cwd: &Path) -> Vec<String> {
    lines(cwd, &["remote"])
}

/// Whether the current branch knows where to push to.
pub fn has_upstream(cwd: &Path) -> bool {
    read(cwd, &["rev-parse", "--abbrev-ref", "@{upstream}"]).is_some()
}

/// Commits to pull and to push, when the branch has an upstream.
pub fn behind_and_ahead(cwd: &Path) -> Option<(u32, u32)> {
    let counts = read(cwd, &["rev-list", "--left-right", "--count", "@{upstream}...HEAD"])?;
    let mut counts = counts.split_whitespace().map(str::parse);
    Some((counts.next()?.ok()?, counts.next()?.ok()?))
}

/// Every changed file.
pub fn changes(cwd: &Path) -> Vec<Change> {
    let Some(status) = read(cwd, &["status", "--porcelain", "-z"]) else { return Vec::new() };
    if status.is_empty() {
        return Vec::new();
    }
    let Some(top) = lines(cwd, &["rev-parse", "--show-toplevel"]).into_iter().next() else {
        return Vec::new();
    };
    let here = fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_owned());
    parse_status(&status, Path::new(&top), &here)
}

fn parse_status(status: &str, top: &Path, here: &Path) -> Vec<Change> {
    let mut found = Vec::new();
    let mut entries = status.split('\0');
    while let Some(entry) = entries.next() {
        let mut letters = entry.chars();
        let (Some(index), Some(worktree), Some(' ')) =
            (letters.next(), letters.next(), letters.next())
        else {
            continue;
        };
        if matches!(index, 'R' | 'C') || matches!(worktree, 'R' | 'C') {
            entries.next(); // the old name follows
        }
        let name = letters.as_str();
        let mut path = paths::relative(&top.join(name), here).display().to_string();
        if name.ends_with('/') {
            path.push('/');
        }
        found.push(Change { index, worktree, path });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_status_of_every_file() {
        let status = " M README.md\0R  new.rs\0old.rs\0?? web/\0UU both.rs\0";
        let found = parse_status(status, Path::new("/r"), Path::new("/r/web"));
        let paths: Vec<_> = found.iter().map(|change| change.path.as_str()).collect();
        assert_eq!(paths, ["../README.md", "../new.rs", "./", "../both.rs"]);
        assert!(found[0].is_edited() && !found[0].is_staged());
        assert!(found[1].is_staged() && !found[1].can_be_added());
        assert!(found[2].can_be_added() && !found[2].is_staged());
        assert!(found[3].is_conflict());
    }
}
