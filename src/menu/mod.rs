//! A menu under the prompt: arrows or typing to choose, Return to take it.
//!
//! It draws on the terminal itself, so shells can capture the choice from standard output.

mod item;
mod key;
mod list;
mod terminal;

pub use item::Item;
pub use key::Key;
pub use list::{Menu, Outcome};
pub use terminal::{choose, columns, read_key};

#[cfg(test)]
mod tests;
