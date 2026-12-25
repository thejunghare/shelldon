//! The provider's list of models, and which of them to try first.

use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde::Deserialize;

use super::{Compat, Error};
use crate::llm::registry::Hosting;
use crate::text::pattern;

const TIMEOUT: Duration = Duration::from_secs(10);

/// Entries that aren't chat models: embeddings, rerankers, guards, vision, speech...
static NOT_CHAT: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"(?i)embed|rerank|retriev|guard|safety|reward|vision|vlm|-vl\b|vila|neva|clip|ocr|parse|",
        r"asr|tts|riva|whisper|canary|parakeet|audio|speech|detect|pii|deplot|kosmos|paligemma|",
        r"fuyu|cosmos|sdxl|flux|diffusion|bge|translate|image|veo|aqa|moderation"
    ))
});

/// Hints in names of small, fast models, best first: these answer quickest.
const FAST: [&str; 14] = [
    "nano", "mini", "flash", "instant", "1b", "3b", "4b", "8b", "7b", "9b", "12b", "small", "20b",
    "instruct",
];

#[derive(Deserialize)]
#[serde(untagged)]
enum Catalog {
    Wrapped { data: Vec<Model> },
    Bare(Vec<Model>), // Together
}

#[derive(Deserialize)]
struct Model {
    id: String,
    #[serde(rename = "type")]
    kind: Option<String>,
}

impl Compat {
    /// Models this key can use; none if the list can't be fetched.
    ///
    /// # Errors
    /// When the provider can't be reached at all, or refuses the key.
    pub(super) async fn catalog(&self, key: &str) -> Result<Vec<String>, Error> {
        let known = self.state().catalog.clone();
        if !known.is_empty() {
            return Ok(known);
        }
        let url = format!("{}/models", self.spec.base_url);
        let response = match self.authorized(self.http.get(url), key).timeout(TIMEOUT).send().await
        {
            Ok(response) => response,
            Err(error) => {
                let error = error.without_url();
                log::warn!("{} model list unavailable: {error}", self.spec.label);
                return if error.is_connect() {
                    Err(Error::Failed(self.spec.unreachable(&error.to_string())))
                } else {
                    Ok(Vec::new())
                };
            }
        };
        match response.status().as_u16() {
            200 => {}
            401 | 403 => return Err(Error::Failed(self.spec.rejected_key())),
            _ => return Ok(Vec::new()),
        }
        let models = match response.json().await {
            Ok(Catalog::Wrapped { data }) => data,
            Ok(Catalog::Bare(models)) => models,
            Err(_) => Vec::new(),
        };
        let can_chat =
            |model: &Model| matches!(model.kind.as_deref(), None | Some("chat" | "language"));
        let ids = models.into_iter().filter(can_chat).map(|model| {
            match model.id.strip_prefix("models/") {
                Some(id) => id.to_owned(), // Gemini
                None => model.id,
            }
        });
        let ids: Vec<_> = ids.filter(|id| !id.is_empty()).collect();
        self.state().catalog.clone_from(&ids);
        Ok(ids)
    }

    /// The chat models of a list: free ones first, then small and fast ones.
    pub(in crate::llm) fn rank(&self, ids: &[String]) -> Vec<String> {
        let free_suffix = match self.spec.hosting {
            Hosting::Cloud { free_suffix, .. } => free_suffix,
            Hosting::Local { .. } => None,
        };
        let mut chat: Vec<_> = ids.iter().filter(|id| !NOT_CHAT.is_match(id)).cloned().collect();
        chat.sort_by_key(|id| {
            let name = id.to_lowercase();
            let costs = free_suffix.is_some_and(|suffix| !name.ends_with(suffix));
            let speed = FAST.iter().position(|hint| name.contains(hint)).unwrap_or(FAST.len());
            (costs, speed)
        });
        chat
    }
}
