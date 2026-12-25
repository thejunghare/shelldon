//! Everything that asks the SI: explain, `# requests`, `why` and suggestions.

mod answer;
mod context;
mod explain;
mod generate;
mod prompts;
mod suggest;
mod why;

pub use explain::{Explained, explain};
pub use generate::{Command, generate};
pub use suggest::{Suggestions, complete, suggest};
pub use why::{Diagnosis, why};

/// Longest answer for an explanation.
const EXPLANATION_TOKENS: u32 = 600;
