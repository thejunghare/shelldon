//! Plain English in, one command out.

use std::fmt;
use std::path::Path;
use std::sync::{Arc, LazyLock};

use regex::Regex;

use super::{context, prompts};
use crate::project::Step;
use crate::text::pattern;
use crate::{App, Error, Result, privacy, project, risk};

static COMMAND: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?im)^\s*COMMAND\s*:\s*(.+)$"));
static RISK: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?im)^\s*RISK\s*:\s*(.+)$"));
/// The ways models say that nothing can go wrong.
static NO_RISK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^(?:(?:none\b.*|no|n/?a|no risks?|nothing)?\.?)$"));
/// A copy or move that would overwrite a file without asking.
static OVERWRITES: LazyLock<fancy_regex::Regex> =
    LazyLock::new(|| risk::lookaround_pattern(r"(^|&&\s*|;\s*)(cp|mv)(?=\s)(?![^;&|]*\s-\w*[in])"));

/// A command the SI wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// The command line; starts with `#` when it's a question back.
    pub line: String,
    /// What it could destroy, in one sentence.
    pub risk: Option<String>,
}

impl fmt::Display for Command {
    /// The form the shells read: the command, then the risk or nothing on the next line.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}\n{}", self.line, self.risk.as_deref().unwrap_or_default())
    }
}

/// Turns a request into a command for the folder `cwd`.
///
/// # Errors
/// When the request is empty, or no model answers with a command.
pub async fn generate(app: &Arc<App>, request: &str, cwd: &Path) -> Result<Command> {
    let request = request.trim().trim_start_matches('#').trim();
    if request.is_empty() {
        return Err(Error::usage("Type what you want after #, e.g.  # make a new folder here"));
    }
    let folder = cwd.to_owned();
    let place = app.blocking(move |app| describe(app, &folder)).await??;
    let answer = app.llm.complete(prompts::generate(&privacy::redact(request), &place)).await?;
    read_answer(&answer.text, cwd)
        .ok_or_else(|| Error::usage("The SI didn't return a command. Try rephrasing."))
}

/// Where the request is made. File names are only included for a model on this Mac.
fn describe(app: &App, cwd: &Path) -> Result<String> {
    let project = project::read(cwd, &app.config.home, None);
    let mut place = context::describe(cwd, &app.config.home, &project);
    let usual = |step: &Step| format!("{} ({})", step.command, step.why.to_lowercase());
    let usual: Vec<_> = project.steps.iter().take(4).map(usual).collect();
    if !usual.is_empty() {
        place = format!("{place}\nUsual commands here: {}", usual.join("; "));
    }
    if app.llm.is_local()? {
        place = format!("{place}\n{}", context::surroundings(cwd));
    }
    Ok(place)
}

/// The command in a model's answer, checked for risks the model didn't mention.
fn read_answer(answer: &str, cwd: &Path) -> Option<Command> {
    let line = match COMMAND.captures(answer) {
        Some(found) => found[1].to_owned(),
        None => answer.trim().lines().next()?.to_owned(),
    };
    let line = tidy(&line, cwd);
    if line.is_empty() {
        return None;
    }
    let said = RISK.captures(answer).map(|found| found[1].trim().to_owned());
    let risk = said.filter(|said| !NO_RISK.is_match(said));
    let risk = risk.or_else(|| risk::of(&line).map(str::to_owned));
    Some(Command { line, risk })
}

/// Fixes that need no model: no prompt sign, short paths, and no silent overwriting.
fn tidy(command: &str, cwd: &Path) -> String {
    let command = command.trim().trim_matches('`').trim();
    let command = command.strip_prefix("$ ").unwrap_or(command);
    let command = shorten_paths(command, cwd);
    OVERWRITES.replace_all(&command, "$1$2 -i").into_owned()
}

/// Makes full paths into this folder relative to it.
fn shorten_paths(command: &str, cwd: &Path) -> String {
    let folder = format!("{}/", cwd.display().to_string().trim_end_matches('/'));
    if folder.matches('/').count() < 3 {
        return command.to_owned(); // "/tmp/" and shorter could be meant literally
    }
    let is_inside_a_path = |c: char| c.is_alphanumeric() || "_/.~-".contains(c);
    let mut pieces = command.split(&folder);
    let mut short = pieces.next().unwrap_or_default().to_owned();
    for piece in pieces {
        if short.ends_with(is_inside_a_path) {
            short += &folder;
        }
        short += piece;
    }
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidies_the_answer() {
        for (cwd, answer, want) in [
            ("/tmp/shop", "`cat /tmp/shop/a.txt`", "cat a.txt"),
            (
                "/tmp/shop",
                "cat /tmp/shop2/a.txt /private/tmp/shop/b",
                "cat /tmp/shop2/a.txt /private/tmp/shop/b",
            ),
            ("/", "ls /etc", "ls /etc"),
            ("/tmp/shop", "$ ls", "ls"),
            ("/tmp/shop", "cp a b", "cp -i a b"),
            ("/tmp/shop", "mkdir -p x && mv a x", "mkdir -p x && mv -i a x"),
            ("/tmp/shop", "cp -Rn a b", "cp -Rn a b"),
            ("/tmp/shop", "mv -i a b", "mv -i a b"),
            ("/tmp/shop", "grep mv notes", "grep mv notes"),
        ] {
            assert_eq!(tidy(answer, Path::new(cwd)), want);
        }
    }

    #[test]
    fn no_risk_in_other_words() {
        for risk in ["", "none", "None.", "no risk", "N/A", "none, only reads files"] {
            assert!(NO_RISK.is_match(risk), "{risk}");
        }
        for risk in ["No undo: deletes the file.", "Deletes old.log.", "nothing can bring it back"]
        {
            assert!(!NO_RISK.is_match(risk), "{risk}");
        }
    }

    #[test]
    fn reads_the_command_and_its_risk() {
        let read = |answer: &str| read_answer(answer, Path::new("/tmp/shop")).unwrap();
        assert_eq!(read("COMMAND: ls -la\nRISK: none").to_string(), "ls -la\n");
        let hidden = read("COMMAND: rm old.log\nRISK: none");
        assert_eq!(hidden.risk.as_deref(), Some("Deletes files. They skip the Trash."));
        assert_eq!(read("command: wipe x\nrisk: Wipes x.").risk.as_deref(), Some("Wipes x."));
        assert_eq!(read("ls\nThis lists files.").line, "ls");
        assert_eq!(read_answer(" \n", Path::new("/")), None);
    }
}
