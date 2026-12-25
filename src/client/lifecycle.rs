//! Starting, stopping and replacing the daemon.

use std::fs;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process, test_kill_process};

use super::{Client, Error};
use crate::protocol::Kind;
use crate::{daemon, shell};

const START_LIMIT: Duration = Duration::from_secs(4);
const STOP_LIMIT: Duration = Duration::from_secs(3);
const PAUSE: Duration = Duration::from_millis(25);
/// How the daemon looks in a list of processes: this program, or the older one in Python.
const PROCESS_NAMES: [&str; 2] = ["ait daemon", "-m aitd"];

impl Client<'_> {
    /// Whether a daemon listens on the socket.
    pub fn is_running(&self) -> bool {
        self.connect().is_ok()
    }

    /// Starts the daemon if it isn't running, and waits until it can be reached.
    ///
    /// # Errors
    /// When it doesn't start.
    pub fn start(&self) -> Result<(), Error> {
        if self.is_running() {
            return Ok(());
        }
        Command::new(std::env::current_exe()?)
            .arg("daemon")
            .env("AIT_SOCK", &self.config.socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        if wait_until(START_LIMIT, || self.is_running()) { Ok(()) } else { Err(Error::Unreachable) }
    }

    /// Stops the daemon behind this socket, never another one, and waits until it's gone.
    pub fn stop(&self) {
        if let Some(pid) = self.daemon_pid()
            && kill_process(pid, Signal::TERM).is_ok()
        {
            wait_until(STOP_LIMIT, || test_kill_process(pid).is_err());
        }
        for path in [&self.config.socket, &self.config.pid_file()] {
            let _ = fs::remove_file(path); // usually the daemon has done it
        }
    }

    /// Makes sure the running daemon is this build of the program, so updates never need
    /// `ait restart`.
    ///
    /// # Errors
    /// When the daemon doesn't start.
    pub fn refresh(&self) -> Result<(), Error> {
        let impatient = Client::new(self.config).with_timeout(Duration::from_secs(5));
        if let Ok(pong) = impatient.request(Kind::Ping, "") {
            if build_in(&pong).is_some_and(|build| build >= daemon::build()) {
                return Ok(());
            }
            self.stop();
        }
        self.start()
    }

    /// The process that serves this socket, if it really is a daemon.
    fn daemon_pid(&self) -> Option<Pid> {
        let number: i32 = fs::read_to_string(self.config.pid_file()).ok()?.trim().parse().ok()?;
        let mut ps = Command::new("ps");
        ps.args(["-o", "command=", "-p", &number.to_string()]);
        let command = shell::output(&mut ps, Duration::from_secs(2))?;
        let is_daemon = PROCESS_NAMES.iter().any(|name| command.contains(name));
        Pid::from_raw(number).filter(|_| is_daemon)
    }
}

/// The build a daemon reports when pinged.
fn build_in(pong: &str) -> Option<u64> {
    pong.rsplit_once("build=")?.1.trim().parse().ok()
}

/// Whether `done` came true in time.
fn wait_until(limit: Duration, done: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while !done() {
        if start.elapsed() > limit {
            return false;
        }
        thread::sleep(PAUSE);
    }
    true
}
