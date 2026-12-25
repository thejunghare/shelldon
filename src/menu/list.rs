//! What a menu holds and how it reacts to keys. Drawing it on a terminal is separate.

use super::{Item, Key};
use crate::text::{Frame, Theme, cut, spread, width};

const FOOTER: &str = "↑↓ move · ⏎ choose · esc close";
const NOTHING: &str = "  Nothing matches. Backspace to widen.";

/// How a menu ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// This was chosen.
    Taken(String),
    /// It was closed without choosing.
    Closed,
}

/// A list to choose from, narrowed by typing.
#[derive(Debug)]
pub struct Menu {
    title: String,
    items: Vec<Item>,
    query: String,
    shown: Vec<usize>, // positions in `items`
    at: usize,         // position in `shown`
    top: usize,        // the first line on screen
}

impl Menu {
    /// A menu that starts out narrowed to `query`.
    pub fn new(title: impl Into<String>, items: Vec<Item>, query: impl Into<String>) -> Self {
        let (title, query) = (title.into(), query.into());
        let mut menu = Self { title, items, query, shown: Vec::new(), at: 0, top: 0 };
        menu.filter();
        menu
    }

    /// The items that match, best first.
    pub fn shown(&self) -> impl ExactSizeIterator<Item = &Item> {
        self.shown.iter().map(|index| &self.items[*index])
    }

    /// The item Return would take.
    pub fn picked(&self) -> Option<&Item> {
        self.shown.get(self.at).map(|index| &self.items[*index])
    }

    /// Reacts to a key; returns how the menu ended, if it did.
    pub fn press(&mut self, key: Key) -> Option<Outcome> {
        let count = self.shown.len();
        match key {
            Key::Take => return self.picked().map(|item| Outcome::Taken(item.value.clone())),
            Key::Close => return Some(Outcome::Closed),
            Key::Backspace if self.query.is_empty() => return Some(Outcome::Closed),
            Key::Up if count > 0 => self.at = (self.at + count - 1) % count,
            Key::Down if count > 0 => self.at = (self.at + 1) % count,
            Key::Backspace => self.search(|query| {
                query.pop();
            }),
            Key::Clear => self.search(String::clear),
            Key::Char(c) => self.search(|query| query.push(c)),
            Key::Up | Key::Down | Key::Other => {}
        }
        None
    }

    fn search(&mut self, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.filter();
    }

    /// Every typed word must appear; matches at the start of a command come first.
    fn filter(&mut self) {
        let query = self.query.to_lowercase();
        let query = query.trim();
        let matches = |item: &Item| {
            let text = format!("{} {}", item.value, item.note).to_lowercase();
            query.split_whitespace().all(|word| text.contains(word))
        };
        self.shown = (0..self.items.len()).filter(|index| matches(&self.items[*index])).collect();
        self.shown.sort_by_key(|index| !self.items[*index].value.to_lowercase().starts_with(query));
        (self.at, self.top) = (0, 0);
    }

    /// The menu as lines for a terminal `columns` wide, with at most `rows` items.
    pub fn draw(&mut self, theme: Theme, columns: usize, rows: usize) -> Vec<String> {
        self.top = self.top.max((self.at + 1).saturating_sub(rows)).min(self.at);
        let count = self.shown.len();
        let mut frame = Frame::new(theme, columns, &self.title).footer(FOOTER);
        if count > rows {
            frame = frame.note(format!("{} of {count}", self.at + 1));
        }

        let mut body = vec![self.search_line(theme), String::new()];
        let mut section = None;
        for (position, item) in self.shown().enumerate().skip(self.top).take(rows) {
            if self.query.is_empty() && section != Some(&item.section) {
                section = Some(&item.section);
                if !item.section.is_empty() {
                    body.push(theme.dim(&item.section.to_uppercase()));
                }
            }
            body.push(line(item, position == self.at, theme, frame.room()));
        }
        if count == 0 {
            body.push(theme.dim(NOTHING));
        }
        frame.lines(&body)
    }

    fn search_line(&self, theme: Theme) -> String {
        let text = if self.query.is_empty() {
            theme.dim("type to filter")
        } else {
            self.query.clone() + &theme.dim("▏")
        };
        theme.pick("› ") + &text
    }
}

fn line(item: &Item, picked: bool, theme: Theme, room: usize) -> String {
    let note = cut(&item.note, room / 2);
    let mark = if item.mark.is_empty() { String::new() } else { format!(" {}", item.mark) };
    let value = cut(&item.value, room - 3 - width(&note) - width(&mark));
    let (name, note) = if picked {
        (theme.pick(&format!("▌ {value}")), note)
    } else {
        (format!("  {value}"), theme.dim(&note))
    };
    spread(&(name + &theme.warning(&mark)), &note, room)
}
