//! Talks to the daemon from the shells and the `ait` command, and starts or stops it.

mod lifecycle;

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use crate::Config;
use crate::protocol::{ERROR_PREFIX, Kind, Request};

/// Why there is no answer. The text is shown to the user.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Nothing listens on the socket.
    #[error("Can't reach Shelldon. Try: ait restart")]
    Unreachable,
    /// The daemon took too long.
    #[error("No answer after {}s. Try again.", .0.as_secs())]
    TimedOut(Duration),
    /// The connection broke.
    #[error("No answer. The daemon may have restarted.")]
    Broken(#[from] io::Error),
    /// The daemon answered with an error.
    #[error("{0}")]
    Refused(String),
}

/// A daemon, reached through its socket.
#[derive(Debug)]
pub struct Client<'a> {
    config: &'a Config,
    timeout: Duration,
}

impl<'a> Client<'a> {
    /// A client that waits as long as `AIT_TIMEOUT` says.
    pub fn new(config: &'a Config) -> Self {
        Self { config, timeout: config.env.seconds("AIT_TIMEOUT", 60.0) }
    }

    /// Waits at most `timeout` for an answer.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sends one request and waits for the reply.
    ///
    /// # Errors
    /// When the daemon can't be reached, takes too long, or answers with an error.
    pub fn request(&self, kind: Kind, payload: &str) -> Result<String, Error> {
        let mut stream = self.connect()?;
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
        let request = Request { kind, cwd, payload: payload.to_owned() };
        stream.set_read_timeout(Some(self.timeout))?;
        stream.write_all(&request.encode())?;

        let mut reply = Vec::new();
        stream.read_to_end(&mut reply).map_err(|error| match error.kind() {
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => Error::TimedOut(self.timeout),
            _ => Error::Broken(error),
        })?;
        let reply = String::from_utf8_lossy(&reply).into_owned();
        match reply.strip_prefix(ERROR_PREFIX) {
            Some(message) => Err(Error::Refused(message.to_owned())),
            None => Ok(reply),
        }
    }

    fn connect(&self) -> Result<UnixStream, Error> {
        UnixStream::connect(&self.config.socket).map_err(|_| Error::Unreachable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Env;
    use crate::testing::Folder;
    use std::os::unix::net::UnixListener;

    #[test]
    fn a_request_and_its_reply() {
        let folder = Folder::new();
        let socket = folder.path().join("s");
        let listener = UnixListener::bind(&socket).unwrap();
        let config = Config::new(Env::from([("AIT_SOCK", socket.to_str().unwrap())]));
        let server = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for reply in ["pong", "ERR: no"] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut bytes = [0; 1000];
                let count = stream.read(&mut bytes).unwrap();
                asked.push(Request::decode(&bytes[..count]).unwrap());
                stream.write_all(reply.as_bytes()).unwrap();
            }
            asked
        });
        let client = Client::new(&config);
        assert_eq!(client.request(Kind::Ping, "hi").unwrap(), "pong");
        assert_eq!(client.request(Kind::Ping, "").unwrap_err().to_string(), "no");
        let asked = server.join().unwrap();
        assert_eq!((asked[0].kind, &*asked[0].payload), (Kind::Ping, "hi"));
        assert_eq!(asked[0].cwd, std::env::current_dir().unwrap());
    }

    #[test]
    fn no_daemon() {
        let config = Config::new(Env::from([("AIT_SOCK", "/nonexistent/sock")]));
        let error = Client::new(&config).request(Kind::Ping, "").unwrap_err();
        assert!(matches!(error, Error::Unreachable));
    }
}
