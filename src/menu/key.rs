//! Key presses, read from what a terminal sends.

/// A key the menu reacts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Return, Tab or →.
    Take,
    /// Escape, Ctrl+C, Ctrl+D or Ctrl+G.
    Close,
    /// ↑ or Ctrl+P.
    Up,
    /// ↓ or Ctrl+N.
    Down,
    /// Backspace.
    Backspace,
    /// Ctrl+U.
    Clear,
    /// A character to search for.
    Char(char),
    /// Anything else.
    Other,
}

impl Key {
    /// The keys in some input. An escape sequence counts as one.
    pub fn read_all(input: &str) -> Vec<Self> {
        let mut keys = Vec::new();
        let mut rest = input;
        while let Some(first) = rest.chars().next() {
            let sequence = if first == '\x1b' { escape_sequence(rest) } else { None };
            let (key, length) = match sequence {
                Some(sequence) => (Self::from_sequence(sequence), sequence.len()),
                None => (Self::from_char(first), first.len_utf8()),
            };
            keys.push(key);
            rest = &rest[length..];
        }
        keys
    }

    fn from_char(c: char) -> Self {
        match c {
            '\r' | '\n' | '\t' => Self::Take,
            '\x1b' | '\x03' | '\x04' | '\x07' => Self::Close,
            '\x10' => Self::Up,
            '\x0e' => Self::Down,
            '\x7f' | '\x08' => Self::Backspace,
            '\x15' => Self::Clear,
            c if c.is_control() => Self::Other,
            c => Self::Char(c),
        }
    }

    fn from_sequence(sequence: &str) -> Self {
        match sequence {
            "\x1b[A" | "\x1bOA" => Self::Up,
            "\x1b[B" | "\x1bOB" => Self::Down,
            "\x1b[C" | "\x1bOC" => Self::Take,
            _ => Self::Other,
        }
    }
}

/// The sequence `input` starts with, such as `ESC [ 1 ; 3 C`; `None` for a lone Escape.
fn escape_sequence(input: &str) -> Option<&str> {
    let body = input.strip_prefix('\x1b')?;
    let length = if let Some(body) = body.strip_prefix('[') {
        let end = body.find(|c: char| !c.is_ascii_digit() && c != ';')?;
        let is_final = body[end..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '~');
        is_final.then_some(2 + end + 1)?
    } else {
        body.strip_prefix('O')?.chars().next().filter(char::is_ascii_alphabetic)?;
        3
    };
    Some(&input[..length])
}
