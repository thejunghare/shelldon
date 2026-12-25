//! Small files in `~/.cache/ai-terminal`, readable only by you.

mod cache;
mod file;

pub use cache::DiskCache;
pub use file::{load, save};
