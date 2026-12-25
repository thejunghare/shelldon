//! How many columns text takes, and making it fit.

use textwrap::{Options, WordSplitter};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::strip_ansi;

/// Columns `text` takes on screen: colour codes take none, wide characters two.
pub fn width(text: &str) -> usize {
    strip_ansi(text).width()
}

/// Plain text shortened to `room` columns, ending in … when something was cut.
pub fn cut(text: &str, room: usize) -> String {
    if width(text) <= room {
        return text.to_owned();
    }
    let Some(mut left) = room.checked_sub(1) else { return String::new() };
    let fits = text.chars().take_while(|c| {
        let columns = c.width().unwrap_or(0);
        let fits = columns <= left;
        left = left.saturating_sub(columns);
        fits
    });
    fits.chain(['…']).collect()
}

/// Text filled up with spaces to `room` columns.
pub fn pad(text: &str, room: usize) -> String {
    format!("{text}{}", " ".repeat(room.saturating_sub(width(text))))
}

/// Text broken into lines of at most `room` columns, only ever between words.
pub fn wrap(text: &str, room: usize) -> Vec<String> {
    let options = Options::new(room.max(1)).word_splitter(WordSplitter::NoHyphenation);
    textwrap::wrap(text, options).into_iter().map(|line| line.trim_end().to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_columns_not_characters() {
        assert_eq!(width("\x1b[36mls\x1b[0m"), 2);
        assert_eq!(width("日本"), 4);
        assert_eq!(width("⚠︎"), 1);
    }

    #[test]
    fn cuts_to_fit() {
        assert_eq!(cut("git status", 10), "git status");
        assert_eq!(cut("git status", 5), "git …");
        assert_eq!(cut("日本語", 4), "日…");
        assert_eq!(cut("git", 0), "");
    }
}
