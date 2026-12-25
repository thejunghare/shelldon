//! `ait me`: what Shelldon has learned about how you use the terminal.

use std::collections::HashSet;
use std::path::Path;

use super::{Count, Habits, Summary};
use crate::text::{Frame, Theme, bar, cut, pad, spread, width};
use crate::{Config, shell};

/// Fewer commands than this say nothing yet.
const ENOUGH: u64 = 5;
/// Suggest an alias for something typed this often.
const ALIAS_AFTER: u64 = 10;
const TITLE: &str = "How you use the terminal";

/// The whole page, for a terminal `columns` wide.
pub fn page(habits: &Habits, config: &Config, columns: usize) -> String {
    let theme = config.theme();
    let frame = Frame::new(theme, columns, TITLE).at_least(50);
    let summary = habits.summary();
    if summary.total < ENOUGH {
        let lines = ["Nothing learned yet. Use your terminal as usual,", "then run ait me again."];
        return frame.block(&lines.map(str::to_owned));
    }
    let mut page = Page { theme, room: frame.room(), lines: Vec::new() };
    page.tools(&summary);
    page.favourites(&habits.favourites(3));
    page.pairs(&summary);
    page.folders(&summary, &config.home);
    page.aliases(&aliases(&habits.favourites(2), config.env.get("PATH").unwrap_or_default()));
    let note = format!("{} commands", summary.total);
    frame.note(note).footer("only on this Mac · ait forget").block(&page.lines)
}

struct Page {
    theme: Theme,
    room: usize,
    lines: Vec<String>,
}

impl Page {
    fn heading(&mut self, text: &str) {
        if !self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.lines.push(self.theme.dim(&text.to_uppercase()));
    }

    fn counted(&mut self, text: &str, times: u64) {
        let times = self.theme.dim(&format!("{times}×"));
        self.lines.push(spread(text, &times, self.room));
    }

    fn tools(&mut self, summary: &Summary) {
        let tools = &summary.tools[..summary.tools.len().min(6)];
        let names = tools.iter().map(|(tool, _)| width(tool)).max().unwrap_or(0).min(20);
        let most = tools.first().map_or(0, |(_, times)| *times);
        let space = self.room - names - 8;
        self.heading("You run most");
        for (tool, times) in tools {
            let name = pad(&cut(tool, names), names);
            let bar = self.theme.accent(&pad(&bar(*times, most, space), space));
            let times = self.theme.dim(&format!("{times:>4}"));
            self.lines.push(format!("{name}  {bar}  {times}"));
        }
    }

    fn favourites(&mut self, favourites: &[Count]) {
        if !favourites.is_empty() {
            self.heading("Favourite commands");
        }
        for (command, times) in favourites.iter().take(5) {
            self.counted(&cut(command, self.room - 8), *times);
        }
    }

    fn pairs(&mut self, summary: &Summary) {
        if !summary.pairs.is_empty() {
            self.heading("One after the other");
        }
        let half = (self.room - 12) / 2;
        for (before, next, times) in summary.pairs.iter().take(4) {
            let (arrow, next) = (self.theme.dim("→"), self.theme.accent(&cut(next, half)));
            self.counted(&format!("{} {arrow} {next}", cut(before, half)), *times);
        }
    }

    fn folders(&mut self, summary: &Summary, home: &Path) {
        if !summary.folders.is_empty() {
            self.heading("Where you work");
        }
        for (folder, times) in summary.folders.iter().take(4) {
            let folder = shell::shorten(Path::new(folder), home);
            self.counted(&cut(&folder, self.room - 8), *times);
        }
    }

    fn aliases(&mut self, aliases: &[(String, &str)]) {
        if !aliases.is_empty() {
            self.heading("Save some typing");
        }
        for (name, command) in aliases.iter().take(3) {
            self.lines.push(cut(&format!("alias {name}='{command}'"), self.room));
        }
    }
}

/// Short names that aren't taken, for long commands you type a lot.
fn aliases<'a>(commands: &'a [Count], path: &str) -> Vec<(String, &'a str)> {
    let mut used = HashSet::new();
    let long = commands.iter().filter(|(command, times)| {
        *times >= ALIAS_AFTER
            && command.split_whitespace().count() > 1
            && command.len() >= 8
            && !command.contains('\'')
    });
    let named = long.map(|(command, _)| (initials(command), command.as_str()));
    named
        .filter(|(name, _)| name.chars().count() > 1 && shell::which(name, path).is_none())
        .filter(|(name, _)| used.insert(name.clone()))
        .collect()
}

/// The first letter of every word that has one.
fn initials(command: &str) -> String {
    let letters = command.split_whitespace().filter_map(|word| {
        word.trim_start_matches('-').chars().next().filter(|c| c.is_alphabetic())
    });
    letters.flat_map(char::to_lowercase).collect()
}
