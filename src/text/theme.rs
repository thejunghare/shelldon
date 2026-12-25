//! The shared look. Only the terminal's own colours are used, so it fits light and dark
//! themes: an accent for what you can act on, bold for what matters, dim for the rest.

/// Styles text, or leaves it alone when colours are off.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    colour: bool,
}

impl Theme {
    /// A theme with or without colours.
    pub fn new(colour: bool) -> Self {
        Self { colour }
    }

    /// What matters most: a summary, a title.
    pub fn bold(self, text: &str) -> String {
        self.paint("1", text)
    }

    /// The rest: notes, hints, borders.
    pub fn dim(self, text: &str) -> String {
        self.paint("2", text)
    }

    /// What you can act on: commands.
    pub fn accent(self, text: &str) -> String {
        self.paint("36", text)
    }

    /// The chosen line of a menu.
    pub fn pick(self, text: &str) -> String {
        self.paint("1;36", text)
    }

    /// All is well.
    pub fn good(self, text: &str) -> String {
        self.paint("32", text)
    }

    /// Careful.
    pub fn warning(self, text: &str) -> String {
        self.paint("33", text)
    }

    fn paint(self, code: &str, text: &str) -> String {
        if self.colour && !text.is_empty() {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
}
