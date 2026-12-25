//! Guesses the next command from the last one, the project and your own habits. Worked out
//! on this Mac; nothing is sent anywhere.

mod after;
mod menu;
mod reply;

use std::path::Path;
use std::sync::LazyLock;

pub use menu::menu;
use regex::Regex;
pub use reply::reply;

use crate::habits::Habits;
use crate::project::{self, Project};
use crate::text::{self, pattern};
use crate::{Config, privacy, risk, shell};

/// Commands that install what a project needs.
static INSTALLS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"^(?:(?:npm|pnpm|yarn|bun) (?:install|i|ci)|yarn|uv sync|bundle install|",
        r"flutter pub get|pip3? install -r \S+)$"
    ))
});

static CD: LazyLock<Regex> = LazyLock::new(|| pattern(r"^cd ([\w./~-]+)$"));

/// What the guesses are based on.
#[derive(Debug, Clone, Copy)]
pub struct Sources<'a> {
    /// Paths and settings.
    pub config: &'a Config,
    /// What was learned.
    pub habits: &'a Habits,
}

/// Where the shell is, and what just happened there.
#[derive(Debug, Clone, Copy)]
pub struct Moment<'a> {
    /// The folder you're in.
    pub cwd: &'a Path,
    /// The command you just ran; empty in a new shell.
    pub last: &'a str,
    /// Its exit status.
    pub status: &'a str,
    /// The active virtual environment.
    pub venv: Option<&'a Path>,
    /// Whether you just came into this folder.
    pub entered: bool,
}

impl Moment<'_> {
    fn project(&self, home: &Path) -> Project {
        project::read(self.cwd, home, self.venv)
    }

    fn folder(&self) -> String {
        self.cwd.to_string_lossy().into_owned()
    }
}

/// The likely next command.
pub fn predict(sources: Sources<'_>, moment: Moment<'_>) -> Option<String> {
    let words = shell::split(moment.last);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let home = &sources.config.home;
    if !words.is_empty() && moment.status != "0" {
        return after::failure(moment.cwd, &words, moment.status);
    }
    if let Some(step) = after::success(moment.cwd, home, &words) {
        return Some(step);
    }

    let project = moment.project(home);
    let last = moment.last.trim();
    if was_setting_up(last, &words) {
        return project.steps.into_iter().map(|step| step.command).find(|step| step != last);
    }
    let changes_folder = |word: &&str| matches!(*word, "cd" | "pushd" | "popd" | "z");
    let arrived = moment.entered || words.first().is_none_or(changes_folder);
    if arrived && !project.is_ready() {
        return first_step(project); // it can't run before it's set up
    }
    let folder = moment.folder();
    let fine = |command: &String| is_fine_unasked(command, moment.cwd, home);
    let usual = sources.habits.after(moment.last, &folder);
    if let Some(next) = usual.into_iter().map(|(command, _)| command).find(fine) {
        return Some(next);
    }
    if !arrived {
        return None;
    }
    let here = sources.habits.favourites_in(&folder, 3);
    here.into_iter().map(|(command, _)| command).find(fine).or_else(|| first_step(project))
}

/// A folder from a payload, where an empty field means there is none.
fn folder(field: &str) -> Option<&Path> {
    (!field.is_empty()).then(|| Path::new(field))
}

fn first_step(project: Project) -> Option<String> {
    project.steps.into_iter().next().map(|step| step.command)
}

/// Whether the last command was part of getting the project to run.
fn was_setting_up(last: &str, words: &[&str]) -> bool {
    INSTALLS.is_match(last)
        || words.first() == Some(&"source")
        || words.contains(&"venv")
        || words.starts_with(&["cp", "-n", ".env.example"])
}

/// Whether a command from history is fine to offer without being asked.
fn is_fine_unasked(command: &str, cwd: &Path, home: &Path) -> bool {
    risk::of(command).is_none() && is_fine_in_menu(command, cwd, home)
}

/// Whether a command can be shown for you to choose.
fn is_fine_in_menu(command: &str, cwd: &Path, home: &Path) -> bool {
    text::is_printable(command) && !privacy::has_secret(command) && is_reachable(command, cwd, home)
}

/// False for a `cd` to a folder that isn't there from here.
fn is_reachable(command: &str, cwd: &Path, home: &Path) -> bool {
    CD.captures(command).is_none_or(|cd| shell::absolute(&cd[1], cwd, home).is_dir())
}

#[cfg(test)]
mod tests;
