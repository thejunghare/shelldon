//! Commands you might want now, for the menu on an empty prompt.

use std::path::Path;

use indexmap::IndexMap;

use super::{Moment, Sources, is_fine_in_menu, is_fine_unasked, predict};
use crate::menu::Item;
use crate::{protocol, risk};

const WARNING_SIGN: &str = "⚠︎";

/// Lines for the menu, best first, no repeats. The payload is: status, last command,
/// active venv.
pub fn menu(sources: Sources<'_>, payload: &str, cwd: &Path) -> String {
    let [status, last, venv] = protocol::fields(payload);
    let moment = Moment { cwd, last, status, venv: super::folder(venv), entered: last.is_empty() };
    let home = &sources.config.home;
    let folder = moment.folder();
    let steps = moment.project(home).steps;
    let mut items = Items { cwd, home, found: IndexMap::new() };

    if let Some(likely) = predict(sources, moment) {
        let step = steps.iter().find(|step| step.command == likely);
        let why = step.map_or("Likely next", |step| step.why);
        items.add(likely, why, "Next");
    }
    for (command, _) in sources.habits.after(last, &folder).into_iter().take(3) {
        if is_fine_unasked(&command, cwd, home) {
            items.add(command, "Usually next", "Next");
        }
    }
    for step in steps.into_iter().take(4) {
        items.add(step.command, step.why, "Next");
    }
    for (command, times) in sources.habits.favourites_in(&folder, 2).into_iter().take(5) {
        items.add(command, format!("{times}× here"), "Often here");
    }
    for (command, times) in sources.habits.favourites(3).into_iter().take(5) {
        items.add(command, format!("{times}×"), "Often");
    }
    for (command, times) in sources.habits.recent(200) {
        let note = if times > 1 { format!("{times}×") } else { String::new() };
        items.add(command, note, "Recent");
    }
    items.found.into_values().map(|item| item.encode()).collect::<Vec<_>>().join("\n")
}

struct Items<'a> {
    cwd: &'a Path,
    home: &'a Path,
    found: IndexMap<String, Item>,
}

impl Items<'_> {
    /// Adds a command unless it's there already or shouldn't be shown.
    fn add(&mut self, command: String, note: impl Into<String>, section: &str) {
        if !is_fine_in_menu(&command, self.cwd, self.home) {
            return;
        }
        let mark = if risk::of(&command).is_some() { WARNING_SIGN } else { "" };
        self.found.entry(command.clone()).or_insert_with(|| Item {
            value: command,
            note: note.into(),
            section: section.to_owned(),
            mark: mark.to_owned(),
        });
    }
}
