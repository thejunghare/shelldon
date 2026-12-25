//! What a terminal shows after some output: just the escape sequences shells use for
//! editing a line.

use std::collections::BTreeMap;

use regex::Regex;

/// The screen as text, without trailing spaces.
pub fn render(output: &[u8], width: usize) -> String {
    let output = String::from_utf8_lossy(output);
    let mut screen = Screen { width, ..Screen::default() };
    let piece = Regex::new(r"\x1b\[([?\d;]*)([A-Za-z])|\x1b.|(?s:.)").unwrap();
    for found in piece.captures_iter(&output) {
        let count = found.get(1).and_then(|digits| digits.as_str().parse().ok()).unwrap_or(1);
        match found.get(2) {
            Some(kind) => screen.control(kind.as_str(), count),
            None => screen.print(&found[0]),
        }
    }
    screen.text()
}

#[derive(Default)]
struct Screen {
    width: usize,
    row: usize,
    column: usize,
    cells: BTreeMap<(usize, usize), char>,
}

impl Screen {
    fn control(&mut self, kind: &str, count: usize) {
        let (row, column) = (self.row, self.column);
        match kind {
            "A" => self.row = row.saturating_sub(count),
            "C" => self.column += count,
            "D" => self.column = column.saturating_sub(count),
            "K" => self.cells.retain(|cell, _| cell.0 != row || cell.1 < column),
            "J" => self.cells.retain(|cell, _| *cell < (row, column)),
            _ => {}
        }
    }

    fn print(&mut self, text: &str) {
        match text {
            "\r" => self.column = 0,
            "\n" => self.row += 1,
            "\x08" => self.column = self.column.saturating_sub(1),
            _ => {
                let mut chars = text.chars();
                let (Some(c), None) = (chars.next(), chars.next()) else { return };
                if c < ' ' {
                    return;
                }
                if self.column >= self.width {
                    (self.row, self.column) = (self.row + 1, 0);
                }
                self.cells.insert((self.row, self.column), c);
                self.column += 1;
            }
        }
    }

    fn text(&self) -> String {
        let rows = self.cells.keys().next_back().map_or(0, |cell| cell.0 + 1);
        let line = |row| {
            let cell = |column| self.cells.get(&(row, column)).copied().unwrap_or(' ');
            (0..self.width).map(cell).collect::<String>().trim_end().to_owned()
        };
        (0..rows).map(line).collect::<Vec<_>>().join("\n")
    }
}
