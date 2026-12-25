//! Nothing a file, a project or a model says may control the terminal.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;

use super::pattern;

static COLOUR: LazyLock<Regex> = LazyLock::new(|| pattern(r"\x1b\[[0-9;]*m"));
/// Control, format and separator characters, other than the plain space.
static UNPRINTABLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"[\p{C}\p{Z}--\x20]"));

/// Whether every character shows up as itself: no control characters, escape sequences or
/// invisible ones.
pub fn is_printable(text: &str) -> bool {
    !UNPRINTABLE.is_match(text)
}

/// Text without control characters other than newline and tab. Model output is printed to
/// the terminal, and what the model read must not smuggle in escape sequences that retitle
/// the window, write the clipboard or fake a prompt.
pub fn strip_control(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
}

/// Text without the colour codes this program adds.
pub fn strip_ansi(text: &str) -> Cow<'_, str> {
    COLOUR.replace_all(text, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_sequences_are_stripped() {
        let sneaky = "SUMMARY: ok\x1b]0;pwned\x07\x1b]52;c;ZXZpbA==\x07\nPART: ls\u{9b}2J";
        assert_eq!(strip_control(sneaky), "SUMMARY: ok]0;pwned]52;c;ZXZpbA==\nPART: ls2J");
    }

    #[test]
    fn invisible_characters_are_not_printable() {
        for text in ["git status", "é 日本語 ⚠", ""] {
            assert!(is_printable(text), "{text:?}");
        }
        for text in ["a\nb", "\x1b[m", "a\u{200b}b", "a\u{202e}b", "a\u{a0}b", "\u{9b}"] {
            assert!(!is_printable(text), "{text:?}");
        }
    }
}
