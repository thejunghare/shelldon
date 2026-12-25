//! `ait models`: tries likely models and keeps the fastest that works.

use std::time::{Duration, Instant};

use futures_util::{StreamExt, stream};

use super::{Compat, Error, Message, Question, Task};
use crate::text::{pad, width};

const AT_MOST: usize = 12;
const AT_ONCE: usize = 6;
const TIMEOUT: Duration = Duration::from_secs(12);

struct Tried {
    model: String,
    result: Result<Duration, String>,
}

impl Compat {
    /// What was tried, how it went, and which model is used from now on.
    pub(in crate::llm) async fn probe(&self, key: &str) -> Result<String, Error> {
        let catalog = self.catalog(key).await?;
        let mut models = self.all_candidates(key, self.preferred(Task::Explain)).await?;
        models.truncate(AT_MOST);
        if models.is_empty() {
            return Ok(self.spec.no_models());
        }
        let tries = models.into_iter().map(|model| self.try_out(key, model));
        let tried: Vec<Tried> = stream::iter(tries).buffered(AT_ONCE).collect().await;

        let head = if catalog.is_empty() {
            format!("Couldn't fetch {}'s model list; tried the built-in ones:", self.spec.label)
        } else {
            let count = self.rank(&catalog).len();
            let models = if count == 1 { "model" } else { "models" };
            format!("{}: {count} chat {models} available. Tried the likeliest:", self.spec.label)
        };
        Ok(format!("{head}\n{}\n\n{}", list(&tried), self.settle(&tried)))
    }

    async fn try_out(&self, key: &str, model: String) -> Tried {
        let messages = [Message { role: "user", content: "Reply with the word ok." }];
        let timeout = TIMEOUT.min(self.spec.attempt_timeout);
        let question = Question { model: &model, messages: &messages, max_tokens: 64, timeout };
        let start = Instant::now();
        let reply = self.reply(key, &question).await;
        let result = reply.map(|_| start.elapsed()).map_err(super::Failure::into_reason);
        Tried { model, result }
    }

    /// Uses the fastest model from now on, and says so.
    fn settle(&self, tried: &[Tried]) -> String {
        let mut working: Vec<_> = tried
            .iter()
            .filter_map(|t| t.result.as_ref().ok().map(|took| (*took, t.model.clone())))
            .collect();
        working.sort();
        let working: Vec<String> = working.into_iter().map(|(_, model)| model).collect();
        let Some(best) = working.first() else {
            return format!("None answered. {}", self.spec.busy_advice());
        };
        self.state().memory.remember(best, &working);

        let mut lines = vec![format!("Using {best} from now on (fastest that answered).")];
        let others = working.len() - 1;
        if others > 0 {
            lines.push(format!(
                "If it's busy, Shelldon switches to the other {others} that worked."
            ));
        }
        if self.chosen.is_some() {
            let variable = &self.spec.model_variable;
            lines.push(format!(
                "Note: {variable} is set and takes priority. Remove it to use this one."
            ));
        }
        lines.join("\n")
    }
}

fn list(tried: &[Tried]) -> String {
    let widest = tried.iter().map(|t| width(&t.model)).max().unwrap_or(0);
    let lines = tried.iter().map(|t| {
        let outcome = match &t.result {
            Ok(took) => format!("✓ works ({:.1}s)", took.as_secs_f64()),
            Err(reason) => format!("✗ {reason}"),
        };
        format!("  {}  {outcome}", pad(&t.model, widest))
    });
    lines.collect::<Vec<_>>().join("\n")
}
