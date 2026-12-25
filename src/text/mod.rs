//! Text for the terminal: colours, column widths, frames, and keeping control characters out.

mod panel;
mod sanitize;
mod theme;
mod width;

pub use panel::{Frame, bar, spread};
pub use sanitize::{is_printable, strip_ansi, strip_control};
pub use theme::Theme;
pub use width::{cut, pad, width, wrap};

use regex::Regex;

/// Compiles a pattern written in this program.
///
/// # Panics
/// When the pattern is wrong, which the tests would show: every one of them is used there.
#[expect(clippy::expect_used, reason = "patterns are constants, not input")]
pub(crate) fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("a pattern in the source is valid")
}
