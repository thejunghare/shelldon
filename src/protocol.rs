//! What the shells and the daemon say to each other.
//!
//! Kept trivial so zsh can speak it with `zsocket` and no JSON:
//!
//! ```text
//! request:   <kind>[:<columns>]\0<folder>\0<payload>\0     e.g. "explain:120"
//! response:  UTF-8 text, then the daemon closes the connection;
//!            errors start with "ERR: "
//! ```

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use crate::{Error, Result};

/// Between the fields of a payload or a menu line.
pub const FIELD: char = '\x1f';
/// Between the answer to `why` and the fix to put on the prompt.
pub const FIX: char = '\x1e';
/// What a reply starts with when the request failed.
pub const ERROR_PREFIX: &str = "ERR: ";

const DEFAULT_COLUMNS: usize = 80;

/// How wide the terminal is; some report 0 when they don't know.
fn columns(option: &str) -> usize {
    option.parse().ok().filter(|columns| *columns > 0).unwrap_or(DEFAULT_COLUMNS)
}

/// Declares the request kinds once: the name on the wire, and whether the answer is laid
/// out for a terminal width.
macro_rules! kinds {
    (plain { $($(#[$pdoc:meta])* $plain:ident = $pname:literal,)* }
     wide { $($(#[$wdoc:meta])* $wide:ident = $wname:literal,)* }) => {
        /// What a request asks for.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Kind {
            $($(#[$pdoc])* $plain,)*
            $($(#[$wdoc])* $wide {
                /// Columns of the terminal the answer is for.
                columns: usize,
            },)*
        }

        impl FromStr for Kind {
            type Err = Error;

            fn from_str(text: &str) -> Result<Self> {
                let (name, option) = text.split_once(':').unwrap_or((text, ""));
                match name {
                    $($pname => Ok(Self::$plain),)*
                    $($wname => Ok(Self::$wide {
                        columns: columns(option),
                    }),)*
                    _ => Err(Error::Protocol(format!("unknown request type: {name}"))),
                }
            }
        }

        impl fmt::Display for Kind {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $(Self::$plain => f.write_str($pname),)*
                    $(Self::$wide { columns } => write!(f, "{}:{columns}", $wname),)*
                }
            }
        }
    };
}

kinds! {
    plain {
        /// Is the daemon there, and which build and provider is it running?
        Ping = "ping",
        /// Try the provider's models and keep the fastest.
        Models = "models",
        /// Switch provider.
        Use = "use",
        /// The providers, for the menu.
        Providers = "providers",
        /// Turn plain English into a command.
        Generate = "generate",
        /// Finish the line with the SI.
        Suggest = "suggest",
        /// Finish the line from what's on this Mac.
        Complete = "complete",
        /// Guess the next command, and learn from the last one.
        Next = "next",
        /// Commands you might want now, for the menu.
        Menu = "menu",
        /// Delete what was learned.
        Forget = "forget",
    }
    wide {
        /// Explain a command.
        Explain = "explain",
        /// Explain why the last command failed.
        Why = "why",
        /// Describe the project in this folder.
        Here = "here",
        /// Show how you use the terminal.
        Me = "me",
    }
}

impl Kind {
    /// Whether this fires as you type, which is too often to log.
    pub fn is_frequent(self) -> bool {
        matches!(self, Self::Suggest | Self::Complete | Self::Next)
    }
}

/// One request, as it travels over the socket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// What is asked.
    pub kind: Kind,
    /// The folder the shell is in.
    pub cwd: PathBuf,
    /// The rest; its meaning depends on the kind.
    pub payload: String,
}

impl Request {
    /// The bytes to send.
    pub fn encode(&self) -> Vec<u8> {
        format!("{}\0{}\0{}\0", self.kind, self.cwd.display(), self.payload).into_bytes()
    }

    /// Reads a request back from the bytes of [`Request::encode`].
    ///
    /// # Errors
    /// When a field is missing or the kind is unknown.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let mut fields = bytes.split(|&b| b == 0).map(String::from_utf8_lossy);
        let (Some(kind), Some(cwd), Some(payload), Some(_)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(Error::Protocol("malformed request".to_owned()));
        };
        Ok(Self {
            kind: kind.parse()?,
            cwd: PathBuf::from(cwd.into_owned()),
            payload: payload.into_owned(),
        })
    }
}

/// The first `N` fields of a payload; missing ones are empty.
pub fn fields<const N: usize>(payload: &str) -> [&str; N] {
    let mut parts = payload.split(FIELD);
    std::array::from_fn(|_| parts.next().unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_survive_the_trip() {
        let request = Request {
            kind: Kind::Explain { columns: 120 },
            cwd: "/tmp/ü".into(),
            payload: "ls -la\nfoo".into(),
        };
        assert_eq!(request.encode(), "explain:120\0/tmp/ü\0ls -la\nfoo\0".as_bytes());
        assert_eq!(Request::decode(&request.encode()).unwrap(), request);
    }

    #[test]
    fn odd_requests_are_refused_or_repaired() {
        assert!(Request::decode(b"ping\0/tmp\0").is_err());
        assert!(Request::decode(b"dance\0/tmp\0\0").is_err());
        assert_eq!("why:0".parse::<Kind>().unwrap(), Kind::Why { columns: 80 });
        assert_eq!("why:wide".parse::<Kind>().unwrap(), Kind::Why { columns: 80 });
    }

    #[test]
    fn missing_fields_are_empty() {
        assert_eq!(fields::<3>("a\x1fb"), ["a", "b", ""]);
        assert_eq!(fields::<2>("a\x1fb\x1fc"), ["a", "b"]);
    }
}
