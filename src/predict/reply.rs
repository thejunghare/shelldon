//! The answer to a new prompt: a guess, and a line about a project you just entered.

use std::path::Path;

use super::{Moment, Sources, predict};
use crate::habits::{self, Ran};
use crate::project;
use crate::protocol::{self, FIELD};

/// `<next command>\x1f<line about the project>`.
///
/// The payload is: status, last command, active venv, "1" on entering a folder, your
/// history file (empty = don't learn), the folder the last command ran in, and the command
/// before it.
pub fn reply(sources: Sources<'_>, payload: &str, cwd: &Path) -> String {
    let [status, last, venv, entered, history, ran_in, before] = protocol::fields(payload);
    if !history.is_empty() {
        sources.habits.import_history(Path::new(history), &sources.config.env);
        sources.habits.learn(Ran { command: last, status, folder: ran_in, before });
    }
    let mut moment =
        Moment { cwd, last, status, venv: super::folder(venv), entered: entered == "1" };
    let says_nothing = habits::is_noise(last.trim()) && last.trim() != "cd";
    if says_nothing && !before.is_empty() && !moment.entered {
        (moment.last, moment.status) = (before, "0"); // look through `clear` and `ls`
    }
    let step = predict(sources, moment).unwrap_or_default();
    let about = if moment.entered {
        project::hint(cwd, &moment.project(&sources.config.home)).unwrap_or_default()
    } else {
        String::new()
    };
    format!("{step}{FIELD}{about}")
}
