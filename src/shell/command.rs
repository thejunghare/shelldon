//! Running other programs.

use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// What a program printed, or `None` when it failed, printed something that isn't text or
/// took longer than `limit`. It gets no input, and its errors are dropped.
pub fn output(command: &mut Command, limit: Duration) -> Option<String> {
    let mut child =
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let read = stdout.read_to_end(&mut bytes).map(|_| bytes);
        let _ = sender.send(read); // nobody listens after a timeout
    });
    let Ok(read) = receiver.recv_timeout(limit) else {
        let _ = child.kill(); // may have just finished by itself
        let _ = child.wait();
        return None;
    };
    let succeeded = child.wait().ok()?.success();
    String::from_utf8(read.ok()?).ok().filter(|_| succeeded)
}

/// Where a program is, looking through a `PATH`.
pub fn which(name: &str, path: &str) -> Option<PathBuf> {
    let is_program = |file: &PathBuf| {
        file.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if name.contains('/') {
        return Some(PathBuf::from(name)).filter(is_program);
    }
    path.split(':').map(|folder| Path::new(folder).join(name)).find(is_program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_output_of_programs_that_work() {
        let second = Duration::from_secs(1);
        assert_eq!(output(Command::new("echo").arg("hi"), second).as_deref(), Some("hi\n"));
        assert_eq!(output(&mut Command::new("false"), second), None);
        assert_eq!(output(&mut Command::new("no-such-program"), second), None);
        assert_eq!(output(Command::new("sleep").arg("5"), Duration::from_millis(50)), None);
    }

    #[test]
    fn finds_programs_only() {
        assert_eq!(which("sh", "/nowhere:/bin"), Some("/bin/sh".into()));
        assert_eq!(which("no-such-program", "/bin"), None);
        assert_eq!(which("/etc/hosts", ""), None);
    }
}
