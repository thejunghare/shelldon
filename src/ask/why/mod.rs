//! Why the last command failed, from its exit status and output.

mod screen;
mod status;

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use super::answer::Answer;
use super::{context, prompts};
use crate::protocol::{FIELD, FIX};
use crate::{App, Error, Result, privacy, project, risk};

/// What went wrong, and maybe what to do about it.
#[derive(Debug, PartialEq, Eq)]
pub struct Diagnosis {
    /// The answer, laid out for the terminal.
    pub text: String,
    /// A safe command to put on the prompt. A risky one stays in the answer, to copy by
    /// hand.
    pub fix: Option<String>,
}

impl fmt::Display for Diagnosis {
    /// The form the shells read: the answer, then the fix after a separator.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)?;
        self.fix.as_ref().map_or(Ok(()), |fix| write!(f, "{FIX}{fix}"))
    }
}

/// Explains a failure. The payload is: exit status, command, where the output came from
/// ("screen", "pipe" or "none"), and the output.
///
/// # Errors
/// When no command was run yet, or no model answers.
pub async fn why(app: &Arc<App>, payload: &str, cwd: &Path, columns: usize) -> Result<Diagnosis> {
    let mut fields = payload.splitn(4, FIELD).map(str::trim_end);
    let mut field = || fields.next().unwrap_or_default();
    let (status, command, source, output) = (field(), field().trim(), field(), field());
    if command.is_empty() {
        return Err(Error::usage("Nothing to explain yet. Run a command first."));
    }
    let output = match source {
        "screen" => screen::output_of(command, output),
        _ => screen::last_lines(output),
    };
    let folder = cwd.to_owned();
    let place = app
        .blocking(move |app| {
            let home = &app.config.home;
            context::describe(&folder, home, &project::read(&folder, home, None))
        })
        .await?;
    let (command, output) = (privacy::redact(command), privacy::redact(&output));
    let prompt = prompts::why(&command, &status::meaning(status), &output, &place);
    let answer = Answer::parse(&app.llm.complete(prompt).await?.text);

    let fix = answer.fixes.first().map(|fix| fix.piece.trim().to_owned());
    let is_safe =
        |fix: &String| !fix.is_empty() && !fix.starts_with('#') && risk::of(fix).is_none();
    Ok(Diagnosis { text: answer.render(app.config.theme(), columns), fix: fix.filter(is_safe) })
}

#[cfg(test)]
mod tests;
