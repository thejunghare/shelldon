//! The bash plugin in a real terminal with a fake daemon, on the bash 3.2 of macOS.

mod support;

use support::terminal::{Step, Terminal};

fn session(steps: &[Step]) -> String {
    Terminal::open("/bin/bash", ".bashrc", "ai-terminal.bash", "PS1='% '").run("% ", steps)
}

fn lines(screen: &str) -> Vec<&str> {
    screen.lines().map(str::trim).collect()
}

#[test]
fn a_request_becomes_a_command_that_runs() {
    let screen = session(&[("# say hello\r", r"\nhello")]);
    assert!(lines(&screen).contains(&"hello"), "{screen}");
    assert!(screen.contains("SI · ") && !screen.contains("Thinking"), "{screen}");
}

#[test]
fn risky_commands_wait_for_y() {
    let ask = ("# do something risky\r", "y/n");
    let screen = session(&[ask, ("n", "Not run")]);
    assert!(screen.contains("Deletes things.") && !lines(&screen).contains(&"gone"), "{screen}");
    let screen = session(&[ask, ("y", r"\ngone")]);
    assert!(lines(&screen).contains(&"gone"), "{screen}");
}

#[test]
fn why_explains_and_up_brings_the_fix() {
    let screen = session(&[("false\r", "% "), ("why\r", "first fix"), ("\x1b[A", "echo fixed")]);
    assert!(screen.contains("DIAGNOSIS"), "{screen}");
    assert_eq!(lines(&screen).last(), Some(&"% echo fixed"), "{screen}");
}

#[test]
fn ait_runs_the_program() {
    let screen = session(&[("ait status\r", "build=")]);
    assert!(screen.contains("pong build=99999999999"), "{screen}");
}
