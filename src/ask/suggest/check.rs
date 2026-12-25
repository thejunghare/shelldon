//! Whether an answer is good enough to show.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::complete::{has_shell_syntax, is_separator, is_subcommand};
use crate::risk;
use crate::shell::{self, git};
use crate::text::pattern;

const LONGEST: usize = 160;

static LABEL: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)^(?:[$%]|=>|output:|complete:)\s+"));
static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?i)<[\w .-]+>|\[[\w .-]+\]|\.\.\.|…|path/to|\byour[-_ ]?\w+|\bexample\.(com|org)|",
        r"\bJohn Doe\b|\b(file|dir|folder|branch|repo|user|package|container)[-_]?name\b"
    ))
});
static FLAG: LazyLock<Regex> = LazyLock::new(|| pattern(r"^-\w+$"));

/// Whether the cursor is inside quotes: your own words, not ours to guess.
pub(super) fn has_open_quote(typed: &str) -> bool {
    let mut quote = None;
    let mut chars = typed.chars();
    while let Some(c) = chars.next() {
        match quote {
            _ if c == '\\' && quote != Some('\'') => {
                chars.next();
            }
            Some(open) if c == open => quote = None,
            None if matches!(c, '"' | '\'') => quote = Some(c),
            _ => {}
        }
    }
    quote.is_some()
}

/// The text to add after `typed`, from an answer that should be the whole line. `None` when
/// it's a different command, or prose.
pub(super) fn continuation(typed: &str, answer: &str) -> Option<String> {
    let is_text = |line: &&str| !line.trim_matches([' ', '`']).is_empty();
    let line = answer.lines().map(str::trim).find(is_text)?.trim_matches('`');
    let line = LABEL.replace(line, "");
    let start = typed.trim_start();
    let rest = match line.strip_prefix(start) {
        Some(rest) => rest,
        None => line.strip_prefix(start.trim_end())?.trim_start(),
    };
    let rest = rest.trim_end();
    (!rest.is_empty() && rest.chars().count() <= LONGEST).then(|| rest.to_owned())
}

/// Whether the completed line is safe and believable enough to show.
pub(super) fn holds_up(typed: &str, rest: &str, cwd: &Path, home: &Path) -> bool {
    let line = format!("{typed}{rest}");
    let before: Vec<&str> = typed.split_whitespace().collect();
    let words: Vec<&str> = line.split_whitespace().collect();
    let ends_in_space = typed.ends_with(char::is_whitespace);
    let continues_word = !ends_in_space && !rest.starts_with(char::is_whitespace);
    let Some(last) = before.last() else { return false };

    let is_safe = !PLACEHOLDER.is_match(rest)
        && !rest.trim().is_empty()
        && !has_open_quote(&line)
        && risk::of(&line).is_none(); // never put a risky command one keypress away
    // Without a space typed, the line is as likely finished as not; "ls -la" and links are.
    let is_unfinished =
        ends_in_space || (continues_word && !FLAG.is_match(last) && !last.contains("://"));
    // What to delete is your choice.
    let deletes =
        before.get(1).is_some_and(|w| matches!(*w, "rm" | "remove" | "uninstall" | "delete"));
    if !is_safe || !is_unfinished || deletes {
        return false;
    }
    let new = &words[before.len() - usize::from(continues_word)..];
    let repeats = new.iter().any(|word| word.len() > 1 && before.contains(word));
    !repeats && is_real_git(&words, new, cwd) && has_real_paths(words[0], new, cwd, home)
}

/// Whether git subcommands and branches exist. Lines without git pass.
fn is_real_git(words: &[&str], new: &[&str], cwd: &Path) -> bool {
    let ["git", subcommand, args @ ..] = words else { return true };
    if subcommand.starts_with('-') {
        return true;
    }
    if new.contains(subcommand) && !is_subcommand("git", subcommand) {
        return false;
    }
    match (*subcommand, args) {
        // A new branch needs a new name.
        ("switch", ["-c", name]) | ("checkout", ["-b", name]) | ("branch", [name])
            if new.contains(name) =>
        {
            name.starts_with('-') || !git::branches(cwd).iter().any(|branch| branch == name)
        }
        ("switch" | "checkout" | "merge" | "rebase", [name]) if new.contains(name) => {
            git::branches(cwd).iter().any(|branch| branch == name)
                && git::current_branch(cwd).as_deref() != Some(name)
        }
        _ => true,
    }
}

/// Whether the files a reading command is given exist. Other commands pass.
fn has_real_paths(command: &str, new: &[&str], cwd: &Path, home: &Path) -> bool {
    let reads = ["cd", "cat", "less", "head", "tail", "source", "code", "bat"];
    if !reads.contains(&command) {
        return true;
    }
    let is_path =
        |word: &&&str| !word.starts_with('-') && !word.bytes().all(|b| b.is_ascii_digit());
    new.iter()
        .take_while(|word| !is_separator(word) && !has_shell_syntax(word))
        .filter(is_path)
        .all(|path| shell::absolute(path, cwd, home).exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(typed: &str, answer: &str) -> String {
        let root = Path::new("/");
        let rest = continuation(typed, answer);
        rest.filter(|rest| holds_up(typed, rest, root, root)).unwrap_or_default()
    }

    #[test]
    fn keeps_good_completions() {
        for (typed, answer, want) in [
            ("docker run -it ub", "docker run -it ubuntu bash", "untu bash"),
            ("docker --vers", "`docker --version`", "ion"),
            ("python3 -m ", "$ python3 -m http.server", "http.server"),
            ("git log --one", "git log --oneline\nShows the log", "line"),
        ] {
            assert_eq!(shown(typed, answer), want, "{typed}");
        }
    }

    /// Includes real bad answers from a model with 3 billion parameters.
    #[test]
    fn drops_bad_completions() {
        for (typed, answer) in [
            ("ls -la", "ls -laa"),
            ("ls -la", "ls -la"),
            ("ollama ps", "ollama ps aux"),
            ("git con", "git conduit"),
            ("brew in", ""),
            ("brew in", "<none>"),
            ("brew in", "Sure, here is the command"),
            ("git clone ", "git clone <repo-url>"),
            ("cat ", "cat path/to/file"),
            ("cd ", "cd no-such-folder-here"),
            ("npm i -g x --global ", "npm i -g x --global --global"),
            ("ollama rm ", "ollama rm README.md"),
            ("git commit -m ", "git commit -m \"wip"),
        ] {
            assert_eq!(shown(typed, answer), "", "{answer}");
        }
    }

    #[test]
    fn never_offers_a_risky_command() {
        for (typed, answer) in [
            ("find . -name x ", "find . -name x -delete"),
            ("git restore README.md ", "git restore README.md --worktree"),
            ("ls && ", "ls && rm -r build"),
        ] {
            assert_eq!(shown(typed, answer), "", "{answer}");
        }
    }

    #[test]
    fn knows_when_a_quote_is_open() {
        for (typed, open) in
            [("echo 'a", true), ("echo \"a\\\"", true), ("echo 'a\\'", false), ("it\\'s", false)]
        {
            assert_eq!(has_open_quote(typed), open, "{typed}");
        }
    }
}
