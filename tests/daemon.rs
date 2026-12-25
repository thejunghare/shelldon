//! The real program: starting, stopping and replacing the daemon.

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use support::{AIT, Home, root};

fn run(home: &Home, program: &str, args: &[&str]) -> Output {
    let mut command = Command::new(program);
    command.args(args).env_clear().envs(home.env()).current_dir(home.path()).stdin(Stdio::null());
    command.output().unwrap()
}

fn ait(home: &Home, args: &[&str]) -> String {
    let output = run(home, AIT, args);
    String::from_utf8(output.stdout).unwrap() + &String::from_utf8(output.stderr).unwrap()
}

/// The daemon's process.
fn pid(home: &Home) -> String {
    fs::read_to_string(home.path().join("s.pid")).unwrap()
}

fn is_running(pid: &str) -> bool {
    Command::new("kill").args(["-0", pid]).stderr(Stdio::null()).status().unwrap().success()
}

fn wait_until_gone(pid: &str) {
    let start = Instant::now();
    while is_running(pid) {
        assert!(start.elapsed() < Duration::from_secs(5), "{pid} still runs");
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn start_status_stop() {
    let home = Home::new();
    assert_eq!(ait(&home, &["start"]), "started\n");
    assert_eq!(ait(&home, &["start"]), "already running\n");
    let status = ait(&home, &["status"]);
    let version = env!("CARGO_PKG_VERSION");
    assert!(status.starts_with(&format!("pong {version} (no provider: Ollama isn't")), "{status}");
    let mode = fs::metadata(home.socket()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600); // nobody else may ask
    let pid = pid(&home);
    assert_eq!(ait(&home, &["stop"]), "stopped\n");
    assert!(!is_running(&pid) && !home.socket().exists());
}

#[test]
fn starting_at_the_same_time_gives_one_daemon() {
    let home = Home::new();
    thread::scope(|scope| {
        let starts: Vec<_> = (0..6).map(|_| scope.spawn(|| ait(&home, &["refresh"]))).collect();
        assert!(starts.into_iter().all(|start| start.join().unwrap().is_empty()));
    });
    let running = Command::new("lsof").arg("-t").arg(home.socket()).output().unwrap().stdout;
    assert_eq!(String::from_utf8(running).unwrap().trim(), pid(&home));
    ait(&home, &["stop"]);
}

#[test]
fn a_daemon_leaves_when_its_socket_is_taken_away() {
    let home = Home::new();
    ait(&home, &["start"]);
    let first = pid(&home);
    fs::remove_file(home.socket()).unwrap();
    assert_eq!(ait(&home, &["start"]), "started\n"); // waits for the first to leave
    wait_until_gone(&first);
    assert!(ait(&home, &["status"]).starts_with("pong"));
    ait(&home, &["stop"]);
}

#[test]
fn stopping_spares_other_programs() {
    let home = Home::new();
    let mut other = Command::new("sleep").arg("30").spawn().unwrap();
    fs::write(home.path().join("s.pid"), other.id().to_string()).unwrap(); // reused number
    ait(&home, &["stop"]);
    assert!(other.try_wait().unwrap().is_none());
    other.kill().unwrap();
    other.wait().unwrap();
}

#[test]
fn errors_reach_the_shell() {
    let home = Home::new();
    let output = run(&home, AIT, &["request", "generate", "--start"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(!output.status.success() && text.starts_with("ERR: Type what you want"), "{text}");
    let output = run(&home, AIT, &["request", "nonsense"]);
    assert!(output.stdout.starts_with(b"ERR: ") && !output.status.success());
    ait(&home, &["stop"]);
}

#[test]
fn the_command_works_through_a_link() {
    let home = Home::new();
    let link = home.path().join("ait");
    std::os::unix::fs::symlink(root().join("bin/ait"), &link).unwrap();
    let output = run(&home, link.to_str().unwrap(), &["--version"]);
    assert_eq!(output.stdout, format!("ait {}\n", env!("CARGO_PKG_VERSION")).into_bytes());
}

/// Terminals opened before the update still run the plugin that called Python.
#[test]
fn plugins_from_before_rust_keep_working() {
    let home = Home::new();
    let python = |args: &[&str]| {
        let mut command = Command::new("python3");
        command.args(args).env_clear().envs(home.env()).current_dir(home.path());
        command.env("PYTHONPATH", root().join("daemon")).env("PYTHONDONTWRITEBYTECODE", "1");
        command.stdin(Stdio::null()).output().unwrap()
    };
    let output = python(&["-m", "aitd.client", "ping", "--start"]);
    assert!(output.stdout.starts_with(b"pong "), "{output:?}");
    assert!(python(&["-m", "aitd.client", "--refresh"]).status.success());
    ait(&home, &["stop"]);
}
