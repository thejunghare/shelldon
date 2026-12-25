//! A real shell in a real terminal.

use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, PtySize, native_pty_system};
use regex::bytes::Regex;

use super::screen::render;
use super::{Home, fake_daemon, root};

const WIDTH: u16 = 100;
const PATIENCE: Duration = Duration::from_secs(10);
/// Lets the redraw that follows an output happen.
const SETTLE: Duration = Duration::from_millis(300);

/// Keys to press, and a pattern in the output that shows they had their effect.
pub type Step<'a> = (&'a str, &'a str);

/// A shell with the plugin loaded, talking to the fake daemon.
pub struct Terminal {
    shell: Box<dyn Child + Send + Sync>,
    keyboard: Box<dyn Write + Send>,
    incoming: Receiver<Vec<u8>>,
    output: Vec<u8>,
    _home: Home,
}

impl Terminal {
    /// Starts `shell`, whose startup file `startup` sets `settings` and loads `plugin`.
    pub fn open(shell: &str, startup: &str, plugin: &str, settings: &str) -> Self {
        let home = Home::new();
        std::fs::create_dir(home.path().join("shop")).unwrap();
        let plugin = root().join("plugin").join(plugin);
        let startup_text = format!("{settings}\nsource '{}'\n", plugin.display());
        std::fs::write(home.path().join(startup), startup_text).unwrap();
        fake_daemon::serve(&home.socket());

        let size = PtySize { rows: 50, cols: WIDTH, pixel_width: 0, pixel_height: 0 };
        let pty = native_pty_system().openpty(size).unwrap();
        let mut command = CommandBuilder::new(shell);
        command.arg("-i");
        command.cwd(home.path());
        command.env_clear();
        for (name, value) in home.env() {
            command.env(name, value);
        }
        let shell = pty.slave.spawn_command(command).unwrap();
        let (sender, incoming) = channel();
        let mut reader = pty.master.try_clone_reader().unwrap();
        let keyboard = pty.master.take_writer().unwrap();
        thread::spawn(move || {
            let _master = pty.master; // open for as long as something reads
            let mut chunk = [0; 4096];
            while let Ok(count @ 1..) = reader.read(&mut chunk) {
                if sender.send(chunk[..count].to_vec()).is_err() {
                    break;
                }
            }
        });
        Self { shell, keyboard, incoming, output: Vec::new(), _home: home }
    }

    /// Presses the keys of every step; returns what's on the screen in the end.
    pub fn run(mut self, ready: &str, steps: &[Step]) -> String {
        self.wait_for(ready, 0);
        for (keys, seen) in steps {
            let start = self.output.len();
            self.keyboard.write_all(keys.as_bytes()).unwrap();
            self.wait_for(seen, start);
        }
        render(&self.output, WIDTH.into())
    }

    fn wait_for(&mut self, pattern: &str, start: usize) {
        let wanted = Regex::new(pattern).unwrap();
        let end = Instant::now() + PATIENCE;
        while !wanted.is_match(&self.output[start..]) {
            let screen = || render(&self.output, WIDTH.into());
            assert!(Instant::now() < end, "{pattern} never came; the screen:\n{}", screen());
            self.receive(Duration::from_millis(50));
        }
        let end = Instant::now() + SETTLE;
        while Instant::now() < end {
            self.receive(Duration::from_millis(50));
        }
    }

    fn receive(&mut self, limit: Duration) {
        if let Ok(chunk) = self.incoming.recv_timeout(limit) {
            self.output.extend(chunk);
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.shell.kill();
        let _ = self.shell.wait();
    }
}
