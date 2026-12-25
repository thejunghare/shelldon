//! The zsh plugin in a real terminal with a fake daemon: what stays on screen. Text can be
//! sent correctly and still be wiped by the next redraw of the prompt.

mod support;

use regex::Regex;
use support::terminal::{Step, Terminal};

/// zsh turns this on when the prompt is ready for keys.
const READY: &str = r"\x1b\[\?2004h";
/// Accepting a ghost only changes its colour: nothing to wait for but the redraw itself.
const REDRAW: &str = "";
const PLAIN: &str = "PS1='%% '";

fn session(settings: &str, steps: &[Step]) -> String {
    let settings = format!("unsetopt beep\n{settings}");
    Terminal::open("zsh", ".zshrc", "ai-terminal.zsh", &settings).run(READY, steps)
}

fn assert_shows(screen: &str, patterns: &[&str]) {
    for pattern in patterns {
        assert!(Regex::new(pattern).unwrap().is_match(screen), "{pattern} not in\n{screen}");
    }
}

fn printed_lines_survive(prompt: &str) {
    let screen = session(
        prompt,
        &[
            ("cd shop\r", "PROJECT LINE"),
            ("ls -l", "l"),
            ("\x05", r"\d\.\ds"),
            ("\x15# say hello\r", r"\nhello"),
        ],
    );
    assert_shows(
        &screen,
        &[
            "(?m)^  PROJECT LINE$",
            "(?m)^  EXPLANATION$",
            r"(?m)^  \d\.\ds$",
            r"(?m)^  SI · \d\.\ds$",
            "(?m)^hello$",
            "(?m)^% ls -l$",
            "(?m)^% # say hello$", // the request isn't replaced
        ],
    );
    assert_eq!(screen.matches("% echo hello").count(), 1, "{screen}");
    assert!(!screen.contains("Thinking") && !screen.contains("Explaining"), "{screen}");
}

#[test]
fn printed_lines_survive_the_redraw() {
    printed_lines_survive(PLAIN);
}

#[test]
fn printed_lines_survive_the_redraw_of_two_lines() {
    printed_lines_survive(r"PS1=$'folder\n%% '");
}

#[test]
fn the_menu_opens() {
    let screen = session(PLAIN, &[("\t", "esc close")]);
    assert_shows(&screen, &[r"What next\?", "▌ npm start +9×", "  git status +3×"]);
}

fn menu_leaves_a_clean_screen(keys: &str, line: &str) {
    let steps =
        [("echo before\r", r"before\r\n[\s\S]*2004h"), ("\t", "esc close"), (keys, r"\?25h")];
    let screen = session(PLAIN, &steps);
    assert_eq!(screen.lines().collect::<Vec<_>>(), ["% echo before", "before", line], "{screen}");
}

#[test]
fn a_choice_from_the_menu_lands_on_the_prompt() {
    menu_leaves_a_clean_screen("\x1b[B\r", "% git status");
}

#[test]
fn typing_narrows_the_menu() {
    menu_leaves_a_clean_screen("sta 3\r", "% git status");
}

#[test]
fn escape_closes_the_menu() {
    menu_leaves_a_clean_screen("\x1b", "%");
}

#[test]
fn tab_accepts_the_ghost_when_asked_to() {
    let steps = [("git s", "tatus"), ("\t", REDRAW), ("\x01\x0becho [\x19]", "]")];
    let screen = session(&format!("{PLAIN}\nAIT_TAB_ACCEPT=1"), &steps);
    assert_shows(&screen, &[r"echo \[git status\]"]);
}

#[test]
fn tab_still_completes() {
    let steps = [("cd sh", "h"), ("\t", "op"), ("\x01\x0becho [\x19]", "]")];
    assert_shows(&session(PLAIN, &steps), &[r"echo \[cd shop"]);
}

#[test]
fn arrow_accepts_the_ghost_and_option_arrow_a_word() {
    let steps = [("git s", "tatus"), ("\x1b[C", REDRAW), ("\x01\x0becho [\x19]", "]")];
    assert_shows(&session(PLAIN, &steps), &[r"echo \[git status\]"]);
    let steps = [
        ("echo one two\r", r"one two\r\n[\s\S]*2004h"),
        ("echo", "one"),
        ("\x1bf", REDRAW),
        ("\x01\x0btrue [\x19]", "]"),
    ];
    assert_shows(&session(PLAIN, &steps), &[r"true \[echo one\]"]);
}

#[test]
fn risky_commands_wait_for_y() {
    let ask = ("# do something risky\r", "y/n");
    let screen = session(PLAIN, &[ask, ("n", "Not run")]);
    assert_shows(&screen, &["(?m)^% echo gone$", "Not run. Edit it"]);
    assert!(!screen.lines().any(|line| line == "gone"), "{screen}");
    let screen = session(PLAIN, &[ask, ("y", "gone")]);
    assert_shows(&screen, &["(?m)^gone$"]);
}

#[test]
fn why_explains_and_leaves_the_fix_on_the_prompt() {
    let screen = session(PLAIN, &[("false\r", "2004h"), ("why\r", "echo fixed")]);
    assert_shows(&screen, &["DIAGNOSIS", "First fix is on your prompt", "(?m)^% echo fixed$"]);
    assert!(!screen.contains("Looking into it"), "{screen}");
}

#[test]
fn suggestions_can_be_turned_off() {
    let steps = [("ait suggest off\r", "suggestions off"), ("git s", "s")];
    assert_shows(&session(PLAIN, &steps), &["(?m)^% git s$"]);
}

#[test]
fn loading_twice_changes_nothing() {
    let again =
        format!("{PLAIN}\nsource '{}'", support::root().join("plugin/ai-terminal.zsh").display());
    let steps = [("cd sh", "h"), ("\t", "op"), ("\x01\x0becho [\x19]", "]")];
    assert_shows(&session(&again, &steps), &[r"echo \[cd shop"]);
}
