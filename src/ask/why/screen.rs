//! Finds the failed command's output in a dump of the terminal screen.

use std::sync::LazyLock;

use regex::Regex;

use crate::text::pattern;

/// Never send more of the output than this.
const MAX_LINES: usize = 60;
const MAX_CHARS: usize = 6000;

static ESCAPES: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\x1b\[[0-9;?]*[A-Za-z]|\x1b\][^\x07]*\x07"));
static WHY: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bwhy\b"));

/// The output between the command's line and the prompt where `why` was typed. Empty when
/// the command isn't on screen (scrolled away, or another window is in front): better to
/// send nothing than unrelated text.
pub(super) fn output_of(command: &str, screen: &str) -> String {
    let screen = ESCAPES.replace_all(screen, "");
    let mut lines: Vec<&str> = screen.trim_end().lines().collect();
    if lines.last().is_some_and(|line| WHY.is_match(line)) {
        lines.pop();
    }
    let Some(command) = command.trim().lines().next().map(str::trim) else { return String::new() };
    let typed_at = lines.iter().rposition(|line| line.trim_end().ends_with(command));
    typed_at.map_or_else(String::new, |line| last_lines(&lines[line + 1..].join("\n")))
}

/// The end of some output, where the error usually is.
pub(super) fn last_lines(output: &str) -> String {
    let clean = ESCAPES.replace_all(output, "");
    let lines: Vec<&str> = clean.trim_matches('\n').lines().collect();
    let end = lines[lines.len().saturating_sub(MAX_LINES)..].join("\n");
    let excess = end.chars().count().saturating_sub(MAX_CHARS);
    end.chars().skip(excess).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_capped() {
        let output: Vec<_> = (0..500).map(|number| format!("line {number}")).collect();
        let screen = format!("% make\n{}\n% why", output.join("\n"));
        let found = output_of("make", &screen);
        assert_eq!(found.lines().count(), MAX_LINES);
        assert!(found.ends_with("line 499"));
        assert_eq!(last_lines(&"é".repeat(9000)).chars().count(), MAX_CHARS);
    }

    #[test]
    fn nothing_when_the_command_is_not_on_screen() {
        assert_eq!(output_of("npm test", "% ls\nREADME.md\n% why\n"), "");
    }
}
