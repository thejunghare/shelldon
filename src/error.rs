//! The error every request can end in.

use crate::llm;

/// Shorthand for results that fail with [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a request couldn't be answered. The text is shown to the user as it is.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The request itself can't be used, and the message says what to type instead.
    #[error("{0}")]
    Usage(String),
    /// Bytes on the socket that aren't a request.
    #[error("{0}")]
    Protocol(String),
    /// No AI provider, or the provider couldn't answer.
    #[error(transparent)]
    Llm(#[from] llm::Error),
    /// Reading or writing a file or socket failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// A background task stopped before it finished.
    #[error("the request was interrupted")]
    Interrupted(#[from] tokio::task::JoinError),
}

impl Error {
    /// An error the user can fix by asking differently.
    pub fn usage(message: impl Into<String>) -> Self {
        Self::Usage(message.into())
    }
}
