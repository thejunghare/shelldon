//! One daemon per socket.

use std::fs::{self, File, Permissions};
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, UNIX_EPOCH};

use rustix::fs::Mode;
use rustix::fs::{FlockOperation, flock};
use rustix::process::umask;
use tokio::net::UnixListener;

use crate::Config;

/// A daemon that lost its socket needs a moment to notice and leave.
const HANDOVER: Duration = Duration::from_millis(2500);

/// The right to serve a socket, held for as long as this value lives.
#[derive(Debug)]
pub(super) struct Instance {
    socket: PathBuf,
    pid_file: PathBuf,
    /// Which file the socket is, to tell it from one another daemon made later.
    identity: OnceLock<(u64, u64)>,
    _lock: File, // unlocked when closed
}

impl Instance {
    /// Claims the socket, or returns `None` when a daemon that can be reached has it.
    pub(super) async fn claim(config: &Config) -> io::Result<Option<Self>> {
        let lock =
            File::options().create(true).truncate(false).write(true).open(config.lock_file())?;
        let mut waited = Duration::ZERO;
        while flock(&lock, FlockOperation::NonBlockingLockExclusive).is_err() {
            if config.socket.exists() || waited >= HANDOVER {
                return Ok(None);
            }
            let pause = Duration::from_millis(50);
            tokio::time::sleep(pause).await;
            waited += pause;
        }
        Ok(Some(Self {
            socket: config.socket.clone(),
            pid_file: config.pid_file(),
            identity: OnceLock::new(),
            _lock: lock,
        }))
    }

    /// Creates the socket, private from the moment it exists.
    pub(super) fn listen(&self) -> io::Result<UnixListener> {
        remove(&self.socket)?; // left behind by a daemon that crashed
        let before = umask(Mode::from_raw_mode(0o077));
        let listener = UnixListener::bind(&self.socket);
        umask(before);
        let listener = listener?;
        fs::set_permissions(&self.socket, Permissions::from_mode(0o600))?;
        if let Some(identity) = identify(&self.socket) {
            self.identity.get_or_init(|| identity);
        }
        fs::write(&self.pid_file, std::process::id().to_string())?;
        Ok(listener)
    }

    /// Whether the socket is still the one this daemon made.
    pub(super) fn owns_socket(&self) -> bool {
        self.identity.get().copied() == identify(&self.socket)
    }

    /// Cleans up, unless another daemon has taken over.
    pub(super) fn release(self) {
        if self.owns_socket() {
            for path in [&self.socket, &self.pid_file] {
                if let Err(error) = remove(path) {
                    log::warn!("couldn't remove {}: {error}", path.display());
                }
            }
        }
    }
}

fn identify(path: &Path) -> Option<(u64, u64)> {
    fs::metadata(path).ok().map(|file| (file.dev(), file.ino()))
}

fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// When this program was built, in seconds since 1970. Shells compare it with the running
/// daemon's and restart a daemon that is older.
pub fn build() -> u64 {
    let program = std::env::current_exe().and_then(|path| path.metadata());
    let changed = program.and_then(|file| file.modified()).ok();
    let since = changed.and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |time| time.as_secs())
}
