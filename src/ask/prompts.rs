//! What the SI is told. The instructions are plain text files in `prompts/`.

use crate::llm::{Prompt, Task};

use super::EXPLANATION_TOKENS;

const EXPLAIN: &str = include_str!("prompts/explain.txt");
/// Asks for the whole line, not only the missing part: small local models can continue a
/// command but are bad at working out which characters are left to add.
const SUGGEST: &str = include_str!("prompts/suggest.txt");
/// Kept short, with no commands named in the rules: small local models copy any command
/// they see there into answers that don't need it (`cargo run --example bench` measures it).
const GENERATE: &str = include_str!("prompts/generate.txt");
const WHY: &str = include_str!("prompts/why.txt");

pub(super) fn explain(command: &str, context: &str) -> Prompt {
    let user = format!("Context:\n{context}\n\nCommand:\n{command}");
    prompt(Task::Explain, EXPLAIN, user, EXPLANATION_TOKENS)
}

pub(super) fn suggest(typed: &str, context: &str) -> Prompt {
    let user = format!("Context:\n{context}\n\nComplete this line:\n{typed}");
    prompt(Task::Suggest, SUGGEST, user, 100)
}

pub(super) fn generate(request: &str, context: &str) -> Prompt {
    let user = format!("Context:\n{context}\n\nRequest: {request}");
    prompt(Task::Generate, GENERATE, user, 300)
}

pub(super) fn why(command: &str, status: &str, output: &str, context: &str) -> Prompt {
    let output = if output.is_empty() { "(not available)" } else { output };
    let user = format!(
        "Context:\n{context}\n\nCommand:\n{command}\n\nExit status: {status}\n\n\
         Output (last lines):\n{output}"
    );
    prompt(Task::Why, WHY, user, EXPLANATION_TOKENS)
}

fn prompt(task: Task, system: &'static str, user: String, max_tokens: u32) -> Prompt {
    Prompt { task, system: system.trim_end(), user, max_tokens }
}
