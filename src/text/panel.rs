//! Rounded frames, and the pieces that go inside them.

use super::{Theme, cut, pad, width};

const NARROWEST: usize = 40;
const WIDEST: usize = 84;

/// A frame with a title and room for a note, sized to the terminal.
#[derive(Debug)]
pub struct Frame<'a> {
    theme: Theme,
    columns: usize,
    title: &'a str,
    note: String,
    footer: &'a str,
}

impl<'a> Frame<'a> {
    /// A frame for a terminal `columns` wide.
    pub fn new(theme: Theme, columns: usize, title: &'a str) -> Self {
        let columns = columns.clamp(NARROWEST, WIDEST);
        Self { theme, columns, title, note: String::new(), footer: "" }
    }

    /// Never narrower than `columns`.
    pub fn at_least(mut self, columns: usize) -> Self {
        self.columns = self.columns.max(columns);
        self
    }

    /// Small text at the right of the top border.
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }

    /// Small text in the bottom border.
    pub fn footer(mut self, footer: &'a str) -> Self {
        self.footer = footer;
        self
    }

    /// Columns a line of the body may take.
    pub fn room(&self) -> usize {
        self.columns - 8
    }

    /// The framed lines. Lines of the body must already fit [`Frame::room`].
    pub fn lines(&self, body: &[String]) -> Vec<String> {
        let longest = self.inner() - 6;
        let title = self.theme.bold(&cut(self.title, longest));
        let footer = self.theme.dim(&cut(self.footer, longest));
        let side = self.theme.dim("│");
        let row = |line: &str| format!("  {side}  {}  {side}", pad(line, self.room()));

        let mut lines = vec![self.edge('╭', &title, &self.note, '╮'), row("")];
        lines.extend(body.iter().map(|line| row(line)));
        lines.extend([row(""), self.edge('╰', &footer, "", '╯')]);
        lines
    }

    /// The framed lines as one block, with an empty line above and below.
    pub fn block(&self, body: &[String]) -> String {
        format!("\n{}\n", self.lines(body).join("\n"))
    }

    /// Columns between the side borders.
    fn inner(&self) -> usize {
        self.columns - 4
    }

    fn edge(&self, left: char, name: &str, note: &str, right: char) -> String {
        let spaced = |text: &str| if text.is_empty() { String::new() } else { format!(" {text} ") };
        let (name, mut note) = (spaced(name), spaced(note));
        let line = self.inner() - 1 - width(&name);
        if width(&note) >= line {
            note.clear();
        }
        let fill = "─".repeat(line - width(&note));
        let dim = |text: String| self.theme.dim(&text);
        format!("  {}{name}{}{}", dim(format!("{left}─")), dim(fill), dim(format!("{note}{right}")))
    }
}

/// `left` and `right` at the two ends of `room` columns.
pub fn spread(left: &str, right: &str, room: usize) -> String {
    let gap = room.saturating_sub(width(left) + width(right)).max(1);
    format!("{left}{}{right}", " ".repeat(gap))
}

/// A horizontal bar, to an eighth of a column.
pub fn bar(value: u64, most: u64, room: usize) -> String {
    const EIGHTHS: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
    if most == 0 {
        return String::new();
    }
    let share = value as f64 / most as f64;
    let eighths = ((room as f64 * 8.0 * share).round() as usize).max(1);
    format!("{}{}", "█".repeat(eighths / 8), EIGHTHS[eighths % 8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_straight_even_when_notes_do_not_fit() {
        for columns in [10, 40, 84, 200] {
            let frame =
                Frame::new(Theme::new(true), columns, "A rather long title for a small frame")
                    .note("and a note that needs room")
                    .footer("keys");
            let widths: Vec<_> =
                frame.lines(&["x".into(), "日本".into()]).iter().map(|l| width(l)).collect();
            assert!(widths.iter().all(|w| *w == widths[0] && *w <= columns.max(40)), "{widths:?}");
        }
    }

    #[test]
    fn bars_show_eighths() {
        assert_eq!(bar(10, 10, 3), "███");
        assert_eq!(bar(5, 10, 3), "█▌");
        assert_eq!(bar(1, 1000, 3), "▏");
        assert_eq!(bar(0, 0, 3), "");
    }
}
