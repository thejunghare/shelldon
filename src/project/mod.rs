//! Reads the folder you're in: what kind of project it is, whether it's set up, and what
//! you'd probably do next. Everything is worked out on this Mac, without a model.
//!
//! Commands offered here are fixed ones for each kind of project. Text found in a project
//! (script names, a README) is never turned into a command without checking it's plain.

mod kinds;
mod node;
mod page;
mod python;
mod readme;

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::Path;

pub use page::{hint, page};

use crate::{shell, text};

/// Nothing needs more of a file than this to be recognised.
const MAX_FILE: u64 = 200_000;
const MAX_ABOUT: usize = 200;

/// A command that makes sense here, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The command line.
    pub command: String,
    /// What it's for, in a few words.
    pub why: &'static str,
    /// Whether the project can't run before this is done.
    pub is_setup: bool,
}

impl Step {
    /// Something to do in a project that works.
    fn new(command: impl Into<String>, why: &'static str) -> Self {
        Self { command: command.into(), why, is_setup: false }
    }

    /// Something to do before the project works.
    fn setup(command: impl Into<String>, why: &'static str) -> Self {
        Self { command: command.into(), why, is_setup: true }
    }
}

/// What Shelldon knows about a folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Project {
    /// Such as "Next.js project (pnpm)"; empty when the folder isn't a project.
    pub kind: String,
    /// One line from the project itself.
    pub about: String,
    /// Names of its scripts.
    pub scripts: Vec<String>,
    /// What to do next, likeliest first.
    pub steps: Vec<Step>,
}

impl Project {
    /// Whether nothing is left to set up before it can run.
    pub fn is_ready(&self) -> bool {
        !self.steps.first().is_some_and(|step| step.is_setup)
    }

    fn of_kind(kind: impl Into<String>, steps: Vec<Step>) -> Self {
        Self { kind: kind.into(), steps, ..Self::default() }
    }
}

/// A folder being looked at, with the names in it read once.
struct Listing<'a> {
    folder: &'a Path,
    names: HashSet<String>,
}

impl Listing<'_> {
    fn has(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    fn has_any(&self, names: &[&str]) -> bool {
        names.iter().any(|name| self.has(name))
    }

    /// The first of `names` that is here.
    fn find<'n>(&self, names: &[&'n str]) -> Option<&'n str> {
        names.iter().copied().find(|name| self.has(name))
    }

    /// The start of a file; empty when it can't be read.
    fn read(&self, name: &str) -> String {
        let mut bytes = Vec::new();
        if let Ok(file) = fs::File::open(self.folder.join(name)) {
            let _ = file.take(MAX_FILE).read_to_end(&mut bytes); // what was read still counts
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// What's in this folder. `venv` is the shell's active virtual environment, if any.
pub fn read(cwd: &Path, home: &Path, venv: Option<&Path>) -> Project {
    let Ok(entries) = fs::read_dir(cwd) else { return Project::default() };
    if shell::same_place(cwd, home) {
        return Project::default(); // stray files don't make home a project
    }
    let names = entries.flatten().filter_map(|entry| entry.file_name().into_string().ok());
    let listing = Listing { folder: cwd, names: names.collect() };

    let mut project = kinds::recognise(&listing, venv);
    kinds::add_common_steps(&listing, &mut project);
    if !project.kind.is_empty() && project.about.is_empty() {
        project.about = readme::first_sentence(&listing).unwrap_or_default();
    }
    project.about = clean(&project.about);
    project
}

/// Text from a project, safe to print on one line.
fn clean(about: &str) -> String {
    let line = about.replace(char::is_control, " ");
    line.trim().chars().take(MAX_ABOUT).collect::<String>()
}

/// Text from a project's name, safe to print.
fn clean_name(name: &str) -> String {
    text::strip_control(name).replace(['\n', '\t'], "")
}

#[cfg(test)]
mod tests;
