//! What every request to the daemon shares.

use std::sync::Arc;

use crate::ask::{Explained, Suggestions};
use crate::habits::Habits;
use crate::llm::Llm;
use crate::predict::Sources;
use crate::{Config, Result};

/// Settings, what was learned, the AI providers and earlier answers.
#[derive(Debug)]
pub struct App {
    /// Paths and settings.
    pub config: Config,
    /// How you use the terminal.
    pub habits: Habits,
    /// The AI providers.
    pub llm: Arc<Llm>,
    /// Explanations given before.
    pub explained: Explained,
    /// Suggestions given before.
    pub suggestions: Suggestions,
}

impl App {
    /// Opens everything kept on disk.
    pub fn new(config: Config) -> Arc<Self> {
        Arc::new(Self {
            habits: Habits::open(&config.cache_dir),
            llm: Arc::new(Llm::new(&config)),
            explained: Explained::open(&config),
            suggestions: Suggestions::open(&config),
            config,
        })
    }

    /// What predictions are based on.
    pub fn sources(&self) -> Sources<'_> {
        Sources { config: &self.config, habits: &self.habits }
    }

    /// Runs work that reads files or starts programs, without holding up other requests.
    ///
    /// # Errors
    /// When the work stops before it finishes.
    pub async fn blocking<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&Self) -> T + Send + 'static,
    ) -> Result<T> {
        let app = Arc::clone(self);
        Ok(tokio::task::spawn_blocking(move || work(&app)).await?)
    }
}
