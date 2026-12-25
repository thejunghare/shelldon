//! Providers that speak the OpenAI chat API, with a live list of models and a fallback to
//! others when one is missing, busy or rate limited.

mod catalog;
mod chat;
mod memory;
mod probe;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::registry::Spec;
use super::{Answer, Error, Prompt, Task};
use crate::Env;
use chat::{Failure, Message, Question};
use memory::Memory;

/// A model that was busy is skipped for a while; one missing from the account for longer.
const BUSY_FOR: Duration = Duration::from_secs(120);
const MISSING_FOR: Duration = Duration::from_secs(3600);
/// With less time than this left, another model can't answer anyway.
const TOO_LITTLE: Duration = Duration::from_secs(3);
const SUGGEST_BUDGET: Duration = Duration::from_secs(15);

/// One provider, and what was learned about its models.
#[derive(Debug)]
pub(super) struct Compat {
    pub(super) spec: Spec,
    http: reqwest::Client,
    /// Models set in the environment, which win over everything.
    chosen: Option<String>,
    chosen_for_suggest: Option<String>,
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    /// The provider's models, fetched once.
    catalog: Vec<String>,
    /// What worked, also after a restart.
    memory: Memory,
    /// The model that last gave a suggestion.
    suggests: Option<String>,
    /// Model → when it may be tried again.
    cooling: HashMap<String, Instant>,
    /// Models that don't take the `reasoning_effort` setting.
    plain_effort: HashSet<String>,
}

impl Compat {
    pub(super) fn new(spec: Spec, env: &Env, http: reqwest::Client, remembered: PathBuf) -> Self {
        let from_env = |name: &str| env.get(name).map(str::to_owned);
        let suggest_variable = format!("AIT_{}_SUGGEST_MODEL", spec.name.to_uppercase());
        Self {
            chosen: from_env(&spec.model_variable),
            chosen_for_suggest: from_env(&suggest_variable),
            state: Mutex::new(State { memory: Memory::open(remembered), ..State::default() }),
            spec,
            http,
        }
    }

    /// The model to try first: one set in the environment, then what answered last, then
    /// the default.
    pub(super) fn preferred(&self, task: Task) -> Option<String> {
        let state = self.state();
        let (chosen, suggests) = match task {
            Task::Suggest => (&self.chosen_for_suggest, state.suggests.as_ref()),
            _ => (&self.chosen, None),
        };
        let remembered = chosen.as_ref().or(suggests).or(state.memory.model.as_ref());
        remembered.cloned().or_else(|| self.spec.default.map(str::to_owned))
    }

    /// Asks models one after the other until one answers.
    pub(super) async fn complete(&self, key: &str, prompt: &Prompt) -> Result<Answer, Error> {
        let preferred = self.preferred(prompt.task);
        let is_suggestion = prompt.task == Task::Suggest;
        // Suggestions are frequent and may fail: one model, a short wait, no fallback.
        let (models, budget, max_tokens) = match preferred {
            Some(model) if is_suggestion => (vec![model], SUGGEST_BUDGET, 512),
            None if is_suggestion => {
                let mut models = self.candidates(key, None).await?;
                models.truncate(1);
                (models, SUGGEST_BUDGET, 512)
            }
            // Reasoning models think before answering, so leave room for it.
            preferred => (self.candidates(key, preferred).await?, self.spec.budget, 4096),
        };
        if models.is_empty() {
            return Err(Error::Failed(self.spec.no_models()));
        }

        let messages = [
            Message { role: "system", content: prompt.system },
            Message { role: "user", content: &prompt.user },
        ];
        let deadline = Instant::now() + budget;
        let mut problems = Vec::new();
        for model in models {
            let left = deadline.saturating_duration_since(Instant::now());
            if left < TOO_LITTLE {
                break;
            }
            let timeout = self.spec.attempt_timeout.min(left);
            let question = Question { model: &model, messages: &messages, max_tokens, timeout };
            match self.ask(key, &question).await {
                Ok(text) => {
                    self.worked(prompt.task, &model);
                    return Ok(Answer { text, model });
                }
                Err(Failure::Unavailable { reason, wait }) => {
                    log::warn!("{model}: {reason}");
                    problems.push(format!("{model}: {reason}"));
                    self.state().cooling.insert(model, Instant::now() + wait);
                }
                Err(Failure::Fatal(reason)) => return Err(Error::Failed(reason)),
            }
        }
        Err(Error::Failed(if is_suggestion {
            problems.join("; ")
        } else {
            self.spec.all_busy(problems.len())
        }))
    }

    /// Whether there is anything to ask, as far as can be told.
    pub(super) async fn has_models(&self) -> bool {
        self.all_candidates("", None).await.is_ok_and(|models| !models.is_empty())
    }

    /// Models to try in order: the preferred one, ones that worked before, then the rest of
    /// the list, without those that were just busy.
    async fn candidates(&self, key: &str, preferred: Option<String>) -> Result<Vec<String>, Error> {
        let all = self.all_candidates(key, preferred).await?;
        let now = Instant::now();
        let state = self.state();
        let is_ready =
            |model: &&String| state.cooling.get(*model).is_none_or(|until| *until <= now);
        let ready: Vec<_> = all.iter().filter(is_ready).cloned().collect();
        Ok(if ready.is_empty() { all } else { ready })
    }

    async fn all_candidates(
        &self,
        key: &str,
        preferred: Option<String>,
    ) -> Result<Vec<String>, Error> {
        let catalog = self.catalog(key).await?;
        let mut working = self.state().memory.working.clone();
        working.retain(|model| catalog.is_empty() || catalog.contains(model));
        let rest = if catalog.is_empty() {
            self.spec.fallbacks.iter().map(|model| (*model).to_owned()).collect()
        } else {
            self.rank(&catalog)
        };
        let mut seen = HashSet::new();
        let models = preferred.into_iter().chain(working).chain(rest);
        Ok(models.filter(|model| seen.insert(model.clone())).collect())
    }

    fn worked(&self, task: Task, model: &str) {
        let mut state = self.state();
        if task == Task::Suggest {
            state.suggests = Some(model.to_owned());
        } else {
            state.memory.remember(model, &[]);
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
