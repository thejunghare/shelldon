//! What follows from the last command itself: the git cycle, a new folder, a failure.

use std::path::Path;

use crate::shell::git::{self, Change};
use crate::shell::{self, is_plain_name};

/// Exit codes that say nothing went wrong enough to ask `why`: "no match" from grep or
/// test, and commands you stopped.
const NOT_FAILURES: [&str; 6] = ["1", "130", "141", "143", "146", "148"];

/// The step after a command that failed.
pub(super) fn failure(cwd: &Path, words: &[&str], status: &str) -> Option<String> {
    let pushed = words == ["git", "push"];
    if pushed
        && !git::has_upstream(cwd)
        && git::remotes(cwd).iter().any(|remote| remote == "origin")
        && let Some(branch) = git::current_branch(cwd)
    {
        return Some(format!("git push -u origin {branch}"));
    }
    (!NOT_FAILURES.contains(&status)).then(|| "why".to_owned())
}

/// The step that finishes what a command started.
pub(super) fn success(cwd: &Path, home: &Path, words: &[&str]) -> Option<String> {
    if let Some(folder) = new_folder(cwd, home, words) {
        return Some(format!("cd {}", shell::quote_path(&folder)));
    }
    match words {
        ["git", "init", ..] => (!git::changes(cwd).is_empty()).then(|| "git add .".to_owned()),
        ["git", "add", ..] => {
            let staged = git::changes(cwd).iter().any(Change::is_staged);
            staged.then(|| "git commit -m \"".to_owned())
        }
        ["git", "commit", ..] => push(cwd),
        _ => None,
    }
}

/// How to push the current branch, if there's somewhere to push it to.
fn push(cwd: &Path) -> Option<String> {
    let branch = git::current_branch(cwd)?;
    let remotes = git::remotes(cwd);
    let remote = remotes.iter().find(|remote| *remote == "origin").or(remotes.first())?;
    if git::has_upstream(cwd) {
        return Some("git push".to_owned());
    }
    is_plain_name(remote).then(|| format!("git push -u {remote} {branch}"))
}

/// The folder `git clone` or `mkdir` just made.
fn new_folder(cwd: &Path, home: &Path, words: &[&str]) -> Option<String> {
    let args: Vec<_> = words.iter().copied().filter(|word| !word.starts_with('-')).collect();
    let name = match args[..] {
        ["git", "clone", _, folder] | ["mkdir", folder] => folder,
        ["git", "clone", url] => {
            let url = url.trim_end_matches('/');
            let url = url.strip_suffix(".git").unwrap_or(url);
            url.rsplit('/').next()?
        }
        _ => return None,
    };
    let exists = !name.is_empty() && shell::absolute(name, cwd, home).is_dir();
    exists.then(|| name.to_owned())
}
