//! Talking to the rest of the Mac: programs, paths, git, and words on a command line.

mod command;
pub mod git;
mod paths;
mod words;

pub use command::{output, which};
pub use paths::{absolute, expand, printable_names, relative, same_place, shorten};
pub use words::{escape, is_plain_name, quote_path, split};
