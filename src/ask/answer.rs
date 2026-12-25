//! Turns the model's SUMMARY/PART/FIX/WARN/TIP lines into a quiet, native-looking block.
//!
//! No frames, titles or emoji. Hierarchy comes from weight and dimming in the terminal's
//! own colours; colour marks only commands (as in the menus) and warnings.

use std::sync::LazyLock;

use regex::Regex;

use crate::text::{Theme, pattern, width, wrap};

const INDENT: &str = "  ";
/// Between a piece of a command and its meaning.
const GAP: &str = "   ";
const NARROWEST: usize = 40;
const WIDEST: usize = 100;

static LINE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^\s*(SUMMARY|PART|FIX|WARN|TIP)\s*:\s*(.*)$"));

/// A command, or a piece of one, and what it does.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Meaning {
    pub(super) piece: String,
    pub(super) meaning: String,
}

/// What a model said, taken apart.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Answer {
    pub(super) summary: String,
    pub(super) parts: Vec<Meaning>,
    pub(super) fixes: Vec<Meaning>,
    pub(super) warnings: Vec<String>,
    pub(super) tips: Vec<String>,
    /// Lines outside the format, shown only when nothing else is.
    pub(super) other: Vec<String>,
}

impl Answer {
    pub(super) fn parse(raw: &str) -> Self {
        let mut answer = Self::default();
        for line in raw.lines().filter(|line| !line.trim().is_empty()) {
            let Some(found) = LINE.captures(line) else {
                answer.other.push(line.trim().to_owned());
                continue;
            };
            let body = found[2].trim();
            match found[1].to_uppercase().as_str() {
                "SUMMARY" if answer.summary.is_empty() => body.clone_into(&mut answer.summary),
                "PART" => answer.parts.push(Meaning::parse(body)),
                "FIX" => answer.fixes.push(Meaning::parse(body)),
                "WARN" => answer.warnings.push(body.to_owned()),
                "TIP" => answer.tips.push(body.to_owned()),
                _ => {} // a second summary
            }
        }
        answer
    }

    /// The answer as text for a terminal `columns` wide.
    pub(super) fn render(&self, theme: Theme, columns: usize) -> String {
        let columns = columns.clamp(NARROWEST, WIDEST);
        let mut page = Page { theme, room: columns - INDENT.len() - 2, lines: Vec::new() };
        if !self.summary.is_empty() {
            page.paragraph(&self.summary, Theme::bold);
        }
        page.columns(&self.parts);
        page.columns(&self.fixes);
        if page.lines.is_empty() {
            for line in &self.other {
                page.paragraph(line, |_, text| text.to_owned());
            }
        }
        if !self.warnings.is_empty() || !self.tips.is_empty() {
            page.lines.push(String::new());
        }
        for warning in &self.warnings {
            page.paragraph(&format!("⚠︎ {warning}"), Theme::warning);
        }
        for tip in &self.tips {
            page.paragraph(tip, Theme::dim);
        }
        page.lines.join("\n")
    }
}

impl Meaning {
    fn parse(body: &str) -> Self {
        let (piece, meaning) = body.split_once("::").unwrap_or((body, ""));
        Self {
            piece: piece.trim().trim_matches('`').to_owned(),
            meaning: meaning.trim().trim_end_matches('.').to_owned(),
        }
    }
}

struct Page {
    theme: Theme,
    room: usize,
    lines: Vec<String>,
}

impl Page {
    fn paragraph(&mut self, text: &str, style: impl Fn(Theme, &str) -> String) {
        self.hanging(INDENT, text, style);
    }

    /// Text after `lead`, with its other lines starting at the same column.
    fn hanging(&mut self, lead: &str, text: &str, style: impl Fn(Theme, &str) -> String) {
        let start = width(lead);
        for (number, line) in wrap(text, self.room + INDENT.len() - start).iter().enumerate() {
            let before = if number == 0 { lead.to_owned() } else { " ".repeat(start) };
            self.lines.push(before + &style(self.theme, line));
        }
    }

    /// Pieces on the left, their meanings dimmed on the right.
    fn columns(&mut self, meanings: &[Meaning]) {
        let Some(widest) = meanings.iter().map(|m| width(&m.piece)).max() else { return };
        self.lines.push(String::new());
        let left = widest.min(self.room / 2);
        for Meaning { piece, meaning } in meanings {
            let mut filled = width(piece);
            let mut lead = format!("{INDENT}{}", self.theme.accent(piece));
            if filled > left {
                self.paragraph(piece, Theme::accent); // a long piece gets its own line
                (filled, lead) = (0, INDENT.to_owned());
            }
            lead += &" ".repeat(left - filled);
            self.hanging(&(lead + GAP), meaning, Theme::dim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = "SUMMARY: Lists all files with details.\n\
                       PART: ls :: List folder contents\n\
                       PART: -la :: Long format, include hidden files\n\
                       WARN: Nothing risky here.\n\
                       TIP: Add -h for readable sizes.";

    fn render(raw: &str, columns: usize) -> String {
        Answer::parse(raw).render(Theme::new(false), columns)
    }

    #[test]
    fn minimal_layout() {
        let want = "  Lists all files with details.\n\n\
                    \x20 ls    List folder contents\n\
                    \x20 -la   Long format, include hidden files\n\n\
                    \x20 ⚠︎ Nothing risky here.\n\
                    \x20 Add -h for readable sizes.";
        assert_eq!(render(RAW, 60), want);
    }

    #[test]
    fn wraps_to_width() {
        let long = format!("SUMMARY: {0}\nPART: {1} :: {0}", "word ".repeat(60), "x".repeat(40));
        assert!(render(&long, 50).lines().all(|line| width(line) <= 50));
    }

    #[test]
    fn unformatted_answer_is_still_shown() {
        assert_eq!(render("plain answer", 60), "  plain answer");
    }
}
