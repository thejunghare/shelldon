//! One question to one model.

use std::time::Duration;

use reqwest::{RequestBuilder, Response};
use serde::Serialize;
use serde_json::Value;

use super::{BUSY_FOR, Compat, MISSING_FOR};
use crate::llm::registry::Hosting;

const LONGEST_DETAIL: usize = 120;

#[derive(Debug, Clone, Copy, Serialize)]
pub(super) struct Message<'a> {
    pub(super) role: &'static str,
    pub(super) content: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Question<'a> {
    pub(super) model: &'a str,
    pub(super) messages: &'a [Message<'a>],
    pub(super) max_tokens: u32,
    pub(super) timeout: Duration,
}

#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    max_tokens: u32,
    temperature: f32,
    messages: &'a [Message<'a>],
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<&'static str>,
}

/// Why a model didn't answer.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Failure {
    /// This model can't answer right now; another may.
    Unavailable { reason: String, wait: Duration },
    /// No model of this provider will.
    Fatal(String),
}

impl Failure {
    fn busy(reason: impl Into<String>) -> Self {
        Self::Unavailable { reason: reason.into(), wait: BUSY_FOR }
    }

    fn missing(reason: impl Into<String>) -> Self {
        Self::Unavailable { reason: reason.into(), wait: MISSING_FOR }
    }

    pub(super) fn into_reason(self) -> String {
        match self {
            Self::Unavailable { reason, .. } | Self::Fatal(reason) => reason,
        }
    }
}

impl Compat {
    /// The answer to a question.
    pub(super) async fn ask(&self, key: &str, question: &Question<'_>) -> Result<String, Failure> {
        let content = self.reply(key, question).await?;
        let content = content["message"]["content"].as_str().unwrap_or_default();
        if content.trim().is_empty() {
            return Err(Failure::busy("returned an empty answer"));
        }
        Ok(content.to_owned())
    }

    /// The first choice of the reply, whatever it says.
    pub(super) async fn reply(&self, key: &str, question: &Question<'_>) -> Result<Value, Failure> {
        let response = self.post(key, question).await?;
        let status = response.status().as_u16();
        let text = response.text().await.map_err(|error| self.not_sent(error, question))?;
        let mut body: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        if status != 200 {
            let detail = ["detail", "error", "message"].iter().map(|name| &body[*name]);
            let detail = detail.into_iter().find(|value| !value.is_null()).map(describe);
            return Err(self.refused(status, &detail.unwrap_or(text), question.model));
        }
        match body["choices"].get_mut(0) {
            Some(choice) => Ok(choice.take()),
            // OpenRouter reports some failures inside a 200.
            None => {
                let error = &body["error"];
                let code = error["code"].as_u64().and_then(|code| u16::try_from(code).ok());
                Err(self.refused(code.unwrap_or(503), &describe(error), question.model))
            }
        }
    }

    pub(super) fn authorized(&self, mut request: RequestBuilder, key: &str) -> RequestBuilder {
        if let Hosting::Cloud { headers, .. } = self.spec.hosting {
            for (name, value) in headers {
                request = request.header(*name, *value);
            }
        }
        if key.is_empty() { request } else { request.bearer_auth(key) }
    }

    async fn post(&self, key: &str, question: &Question<'_>) -> Result<Response, Failure> {
        let model = question.model;
        // gpt-oss thinks before answering; "low" makes it answer several times faster.
        let low = model.contains("gpt-oss") && !self.state().plain_effort.contains(model);
        let response = self.post_with(key, question, low.then_some("low")).await?;
        if low && matches!(response.status().as_u16(), 400 | 422) {
            self.state().plain_effort.insert(model.to_owned());
            return self.post_with(key, question, None).await;
        }
        Ok(response)
    }

    async fn post_with(
        &self,
        key: &str,
        question: &Question<'_>,
        reasoning_effort: Option<&'static str>,
    ) -> Result<Response, Failure> {
        let body = Body {
            model: question.model,
            max_tokens: question.max_tokens,
            temperature: 0.2,
            messages: question.messages,
            reasoning_effort,
        };
        let url = format!("{}/chat/completions", self.spec.base_url);
        let request = self.authorized(self.http.post(url), key).timeout(question.timeout);
        request.json(&body).send().await.map_err(|error| self.not_sent(error, question))
    }

    fn not_sent(&self, error: reqwest::Error, question: &Question<'_>) -> Failure {
        if error.is_timeout() {
            let seconds = question.timeout.as_secs_f64();
            return Failure::busy(format!("did not answer within {seconds:.0}s"));
        }
        Failure::Fatal(self.spec.unreachable(&error.without_url().to_string()))
    }

    fn refused(&self, status: u16, detail: &str, model: &str) -> Failure {
        let detail: String = detail.chars().take(LONGEST_DETAIL).collect();
        log::warn!("{} {status} from {model}: {detail}", self.spec.label);
        match status {
            404 => Failure::missing("not available for your account"),
            402 => Failure::missing("needs credits"), // OpenRouter: a paid model
            429 => Failure::busy("rate limited"),
            408 | 500 | 502..=504 => Failure::busy("busy right now"),
            401 | 403 => Failure::Fatal(self.spec.rejected_key()),
            _ => Failure::Fatal(format!(
                "{} API error {status} ({model}): {detail}",
                self.spec.label
            )),
        }
    }
}

/// The message in an error, which may be plain text or an object.
fn describe(error: &Value) -> String {
    match error["message"].as_str().or(error.as_str()) {
        Some(message) => message.to_owned(),
        None => error.to_string(),
    }
}
