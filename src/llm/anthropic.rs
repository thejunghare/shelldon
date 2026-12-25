//! Claude, through Anthropic's Messages API.

use std::time::Duration;

use reqwest::{RequestBuilder, StatusCode};
use serde::Deserialize;
use serde_json::json;

use super::{Answer, Error, Prompt, Task};
use crate::Env;

const API_VERSION: &str = "2023-06-01";
const TIMEOUT: Duration = Duration::from_secs(55);
/// Waits before asking again when the API is overloaded.
const RETRIES: [Duration; 2] = [Duration::from_millis(500), Duration::from_secs(1)];

#[derive(Debug)]
pub(super) struct Anthropic {
    http: reqwest::Client,
    url: String,
    explain_model: String,
    suggest_model: String,
}

#[derive(Deserialize)]
struct Reply {
    content: Vec<Block>,
}

#[derive(Deserialize)]
struct Block {
    text: Option<String>, // other blocks, such as thinking, have none
}

#[derive(Deserialize)]
struct Failure {
    error: Detail,
}

#[derive(Deserialize)]
struct Detail {
    message: String,
}

impl Anthropic {
    pub(super) fn new(env: &Env, http: reqwest::Client) -> Self {
        let base = env.get("ANTHROPIC_BASE_URL").unwrap_or("https://api.anthropic.com");
        let model = |name, default: &str| env.get(name).unwrap_or(default).to_owned();
        Self {
            http,
            url: format!("{}/v1/messages", base.trim_end_matches('/')),
            explain_model: model("AIT_EXPLAIN_MODEL", "claude-sonnet-5-5"),
            suggest_model: model("AIT_SUGGEST_MODEL", "claude-haiku-5-5"),
        }
    }

    pub(super) fn model(&self, task: Task) -> &str {
        if task == Task::Suggest { &self.suggest_model } else { &self.explain_model }
    }

    pub(super) fn describe(&self) -> String {
        format!(
            "Anthropic: explain, why and # requests use {}, suggestions use {}.\n\
             Change them with AIT_EXPLAIN_MODEL / AIT_SUGGEST_MODEL, then ait restart.",
            self.explain_model, self.suggest_model
        )
    }

    pub(super) async fn complete(&self, key: &str, prompt: &Prompt) -> Result<Answer, Error> {
        let model = self.model(prompt.task);
        let request = self
            .http
            .post(&self.url)
            .timeout(TIMEOUT)
            .header("x-api-key", key)
            .header("anthropic-version", API_VERSION)
            .json(&json!({
                "model": model,
                "max_tokens": prompt.max_tokens,
                "system": prompt.system,
                "messages": [{"role": "user", "content": prompt.user}],
            }));
        let response = send(request).await.map_err(|e| failed(&e.without_url().to_string()))?;
        let status = response.status();
        let body = response.bytes().await.map_err(|e| failed(&e.without_url().to_string()))?;
        if !status.is_success() {
            let message =
                serde_json::from_slice(&body).map(|failure: Failure| failure.error.message);
            return Err(failed(&message.unwrap_or_else(|_| status.to_string())));
        }
        let reply: Reply =
            serde_json::from_slice(&body).map_err(|_| failed("an answer it can't have meant"))?;
        let text = reply.content.into_iter().filter_map(|block| block.text).collect();
        Ok(Answer { text, model: model.to_owned() })
    }
}

/// Sends a request, again after a moment if the API is overloaded.
async fn send(request: RequestBuilder) -> reqwest::Result<reqwest::Response> {
    for wait in RETRIES {
        let Some(attempt) = request.try_clone() else { break };
        let response = attempt.send().await?;
        let status = response.status();
        if status != StatusCode::TOO_MANY_REQUESTS && !status.is_server_error() {
            return Ok(response);
        }
        tokio::time::sleep(wait).await;
    }
    request.send().await
}

fn failed(why: &str) -> Error {
    Error::Failed(format!("Claude API error: {why}"))
}
