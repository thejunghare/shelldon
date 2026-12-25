//! Draws a menu on the terminal and reads its keys.

use std::fs::File;
use std::io::{self, Read, Write};

use rustix::termios::{
    OptionalActions, SpecialCodeIndex, Termios, tcgetattr, tcgetwinsize, tcsetattr,
};

use super::{Key, Menu, Outcome};
use crate::text::Theme;

const MOST_ROWS: usize = 9;
const FEWEST_ROWS: usize = 3;
/// Lines taken by the frame, the filter and headings.
const AROUND: usize = 12;

/// The terminal, reading single keys. Dropping it puts everything back as it was.
struct Terminal {
    tty: File,
    before: Termios,
    drawn: bool,
}

impl Terminal {
    fn open() -> io::Result<Self> {
        let tty = File::options().read(true).write(true).open("/dev/tty")?;
        let before = tcgetattr(&tty)?;
        let mut raw = before.clone();
        raw.make_raw();
        tcsetattr(&tty, OptionalActions::Drain, &raw)?;
        Ok(Self { tty, before, drawn: false })
    }

    /// Columns and rows.
    fn size(&self) -> (usize, usize) {
        let size = tcgetwinsize(&self.tty).ok().filter(|size| size.ws_col > 0 && size.ws_row > 0);
        size.map_or((80, 24), |size| (size.ws_col.into(), size.ws_row.into()))
    }

    /// Draws below the cursor's line and returns to it. Goes down one row at a time, so the
    /// window scrolls when the prompt is at the bottom.
    fn draw(&mut self, lines: &[String]) -> io::Result<()> {
        let body: String = lines.iter().map(|line| format!("\r\n\x1b[K{line}")).collect();
        self.drawn = true;
        write!(self.tty, "\x1b[?25l{body}\x1b[J\x1b[{}A\r", lines.len())
    }

    /// Waits for keys.
    fn keys(&mut self) -> io::Result<Vec<Key>> {
        let mut bytes = [0; 1024];
        let mut count = self.tty.read(&mut bytes)?;
        if bytes[..count] == *b"\x1b" {
            count += self.read_soon(&mut bytes[count..])?; // the rest of an arrow key?
        }
        if count == 0 {
            return Ok(vec![Key::Close]); // the terminal is gone
        }
        Ok(Key::read_all(&String::from_utf8_lossy(&bytes[..count])))
    }

    /// Reads what arrives within a tenth of a second.
    fn read_soon(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let patient = tcgetattr(&self.tty)?;
        let mut hasty = patient.clone();
        hasty.special_codes[SpecialCodeIndex::VMIN] = 0;
        hasty.special_codes[SpecialCodeIndex::VTIME] = 1;
        tcsetattr(&self.tty, OptionalActions::Now, &hasty)?;
        let count = self.tty.read(bytes);
        tcsetattr(&self.tty, OptionalActions::Now, &patient)?;
        count
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // Nothing more can be done if the terminal is gone.
        if self.drawn {
            let _ = write!(self.tty, "\r\n\x1b[J\x1b[A\x1b[?25h");
        }
        let _ = tcsetattr(&self.tty, OptionalActions::Drain, &self.before);
    }
}

/// Shows the menu until something is chosen or it is closed, and leaves the screen as it
/// was.
///
/// # Errors
/// When there is no terminal.
pub fn choose(menu: &mut Menu, theme: Theme) -> io::Result<Outcome> {
    let mut terminal = Terminal::open()?;
    let (columns, height) = terminal.size();
    let rows = height.saturating_sub(AROUND).clamp(FEWEST_ROWS, MOST_ROWS);
    loop {
        let mut lines = menu.draw(theme, columns, rows);
        lines.truncate(height.saturating_sub(2).max(1));
        terminal.draw(&lines)?;
        for key in terminal.keys()? {
            if let Some(outcome) = menu.press(key) {
                return Ok(outcome);
            }
        }
    }
}

/// Waits for one key, without needing Return.
///
/// # Errors
/// When there is no terminal.
pub fn read_key() -> io::Result<Key> {
    Ok(Terminal::open()?.keys()?.first().copied().unwrap_or(Key::Close))
}

/// How wide the terminal is, when there is one.
pub fn columns() -> Option<usize> {
    let size = tcgetwinsize(File::open("/dev/tty").ok()?).ok()?;
    Some(usize::from(size.ws_col)).filter(|columns| *columns > 0)
}
