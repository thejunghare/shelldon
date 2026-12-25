//! One line of a menu, and how it travels from the daemon.

use crate::protocol::{FIELD, fields};

/// Something to choose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item {
    /// What is chosen.
    pub value: String,
    /// Shown dimmed on the right.
    pub note: String,
    /// The heading it stands under.
    pub section: String,
    /// A warning sign, for commands that can lose data.
    pub mark: String,
}

impl Item {
    /// An item with a note, under no heading.
    pub fn new(value: impl Into<String>, note: impl Into<String>) -> Self {
        Self { value: value.into(), note: note.into(), ..Self::default() }
    }

    /// The item as one line of a reply.
    pub fn encode(&self) -> String {
        [&*self.value, &self.note, &self.section, &self.mark].join(&FIELD.to_string())
    }

    /// The items in a reply; missing fields are empty.
    pub fn decode_all(reply: &str) -> Vec<Self> {
        let decode = |line: &str| {
            let [value, note, section, mark] = fields(line).map(str::to_owned);
            Self { value, note, section, mark }
        };
        reply.lines().filter(|line| !line.is_empty()).map(decode).collect()
    }
}
