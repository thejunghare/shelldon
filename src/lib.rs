//! Shelldon: SI (Shelldon Intelligence) help inside a normal zsh or bash prompt.
//!
//! One program, `ait`, plays every part: the background daemon, the client the shell
//! plugins call, the menus, and the command you type. How the parts fit together:
//!
//! ```text
//! shell plugin ──▶ protocol ──▶ daemon ──▶ complete, predict, project, habits (this Mac only)
//!                                     └──▶ ask ──▶ llm (a model on this Mac or in the cloud)
//! ```
//!
//! Dependencies point one way: `ask` knows about `project` and `habits`, never the reverse.

pub mod app;
pub mod ask;
pub mod cli;
pub mod client;
pub mod complete;
pub mod config;
pub mod daemon;
pub mod error;
pub mod habits;
pub mod llm;
pub mod menu;
pub mod predict;
pub mod privacy;
pub mod project;
pub mod protocol;
pub mod risk;
pub mod shell;
pub mod storage;
#[cfg(test)]
mod testing;
pub mod text;

pub use app::App;
pub use config::{Config, Env};
pub use error::{Error, Result};

/// The version of this program.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
