//! The command line being typed, as far as this module follows it.

/// The last command on a line: its finished words and the one being typed.
#[derive(Debug, PartialEq, Eq)]
pub struct Line<'a> {
    /// Words with a space after them.
    pub words: Vec<&'a str>,
    /// The word at the cursor; empty after a space.
    pub current: &'a str,
}

impl<'a> Line<'a> {
    /// Splits what was typed, or gives up when it uses quoting or other syntax that needs
    /// a real shell to understand.
    pub fn parse(typed: &'a str) -> Option<Self> {
        let typed = typed.trim_start();
        let start = typed
            .rfind(char::is_whitespace)
            .map_or(0, |space| space + typed[space..].chars().next().map_or(0, char::len_utf8));
        let (before, current) = typed.split_at(start);
        let mut words: Vec<_> = before.split_whitespace().collect();
        if let Some(last) = words.iter().rposition(|word| is_separator(word)) {
            words.drain(..=last);
        }
        let plain = !words.iter().any(|word| has_shell_syntax(word)) && !has_shell_syntax(current);
        plain.then_some(Self { words, current })
    }
}

/// Whether a word ends one command and starts the next.
pub fn is_separator(word: &str) -> bool {
    matches!(word, "&&" | "||" | "|" | ";")
}

/// Whether a word holds quotes, variables, wildcards, escapes or anything else that makes
/// it mean more than its text.
pub fn has_shell_syntax(word: &str) -> bool {
    word.contains([
        '"', '\'', '`', '$', '*', '?', '[', ']', '{', '}', '(', ')', '<', '>', '\\', '#', '!', '&',
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_command_being_typed() {
        let line = Line::parse("ls | git  com").unwrap();
        assert_eq!((line.words, line.current), (vec!["git"], "com"));
        let line = Line::parse("  cd ").unwrap();
        assert_eq!((line.words, line.current), (vec!["cd"], ""));
        assert_eq!(Line::parse("cat $HOME/R"), None);
    }
}
