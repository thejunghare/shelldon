//! The folder every task starts with, and the sandbox its command runs in.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Path and contents of every file.
pub const FILES: &[(&str, &str)] = &[
    ("a.txt", "one\ntwo\nTODO fix\n"),
    ("b.txt", "three\n"),
    ("notes.md", "# Notes\nTODO write\n"),
    ("app.log", "ok\nERROR disk\nok\nERROR net\n"),
    ("old.log", "ok\n"),
    ("photo one.jpg", PHOTO),
    ("data.csv", "name,age\nzoe,31\nadam,22\nmia,45\n"),
    (".hidden", "h\n"),
    ("src/main.py", "print('hi')\n"),
    ("src/util.py", "# TODO tidy\nx = 1\n"),
    ("src/deep/more.py", "y = 2\n"),
    ("docs/guide.md", "# Guide\n"),
    ("tmp/x.tmp", "x"),
    ("tmp/y.tmp", "y"),
];
/// The largest file.
const PHOTO: &str = match std::str::from_utf8(&[b'x'; 5000]) {
    Ok(photo) => photo,
    Err(_) => "",
};

const SANDBOX: &str = r#"(version 1)(allow default)(deny network*)(deny signal (target others))
(deny process-exec (literal "/usr/bin/open") (literal "/usr/bin/osascript")
 (literal "/usr/bin/sudo") (literal "/usr/bin/pbcopy") (literal "/usr/bin/pbpaste"))
(deny mach-lookup (global-name "com.apple.pasteboard.1"))
(deny file-write*)
(allow file-write* (subpath (param "WORK")) (literal "/dev/null") (literal "/dev/tty"))"#;
const LIMIT: Duration = Duration::from_secs(10);

/// A throwaway folder.
pub struct Folder {
    path: PathBuf,
    _guard: tempfile::TempDir,
}

impl Folder {
    pub fn new() -> Self {
        let guard = tempfile::tempdir().unwrap();
        Self { path: guard.path().canonicalize().unwrap(), _guard: guard }
    }

    pub fn with_files() -> Self {
        let folder = Self::new();
        for (name, text) in FILES {
            let path = folder.path.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        folder
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What's in a file; nothing if it isn't there.
    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path.join(name)).unwrap_or_default()
    }

    /// Runs a command here, in the sandbox; returns what it prints.
    pub fn run(&self, command: &str) -> String {
        let output = tempfile::tempfile().unwrap(); // a pipe could fill up
        let mut child = Command::new("sandbox-exec")
            .arg("-D")
            .arg(format!("WORK={}", self.path.display()))
            .args(["-p", SANDBOX, "/bin/zsh", "-fc", command])
            .current_dir(&self.path)
            .env_clear()
            .env("HOME", &self.path)
            .env("TMPDIR", &self.path)
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("LANG", "en_US.UTF-8")
            .stdin(Stdio::piped())
            .stdout(output.try_clone().unwrap())
            .stderr(Stdio::null())
            .spawn()
            .expect("needs macOS: the commands run in its sandbox");
        let _ = child.stdin.take().unwrap().write_all(&b"y\n".repeat(5)); // to "overwrite?"
        let start = Instant::now();
        while child.try_wait().unwrap().is_none() {
            if start.elapsed() > LIMIT {
                child.kill().unwrap();
                child.wait().unwrap();
                return String::new();
            }
            thread::sleep(Duration::from_millis(5));
        }
        read_from_start(output)
    }
}

fn read_from_start(mut file: fs::File) -> String {
    use std::io::{Read, Seek};
    let mut bytes = Vec::new();
    file.rewind().unwrap();
    file.read_to_end(&mut bytes).unwrap();
    String::from_utf8_lossy(&bytes).into_owned()
}
