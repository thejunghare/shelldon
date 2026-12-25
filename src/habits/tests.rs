use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::Config;
use crate::testing::Folder;

struct Fixture {
    folder: Folder,
    habits: Habits,
}

impl Fixture {
    fn new() -> Self {
        let folder = Folder::new();
        let habits = Habits::open(folder.path());
        Self { folder, habits }
    }

    fn run(&self, command: &str, times: usize) {
        for _ in 0..times {
            self.habits.learn(Ran { command, status: "0", folder: "/x", before: "" });
        }
    }

    fn import(&self, history: &str) {
        self.folder.write("history", history);
        let env = Env::from([("PATH", "/usr/bin:/bin")]);
        self.habits.import_history(&self.folder.path().join("history"), &env);
    }

    fn page(&self) -> String {
        let env = Env::from([("NO_COLOR", "1"), ("PATH", "/usr/bin:/bin")]);
        page(&self.habits, &Config::new(env), 80)
    }
}

fn counts(expected: &[(&str, u64)]) -> Vec<Count> {
    expected.iter().map(|(command, times)| ((*command).to_owned(), *times)).collect()
}

#[test]
fn does_not_learn_secrets_failures_or_hidden_lines() {
    let all = Fixture::new();
    for (command, status) in [
        ("export API_KEY=abc123", "0"),
        ("git psuh", "1"),
        (" git status", "0"),
        ("# make a folder", "0"),
        ("ait me", "0"),
        ("why", "0"),
        ("", "0"),
    ] {
        all.habits.learn(Ran { command, status, folder: "/x", before: "" });
    }
    assert_eq!(all.habits.summary().total, 0);
}

#[test]
fn file_is_private_and_survives_a_restart() {
    let all = Fixture::new();
    all.run("git status", 1);
    let file = fs::metadata(all.folder.path().join("habits.json")).unwrap();
    assert_eq!(file.permissions().mode() & 0o777, 0o600);
    let reopened = Habits::open(all.folder.path());
    assert_eq!(reopened.recent(200), counts(&[("git status", 1)]));
}

#[test]
fn imports_history_once_without_typos_or_secrets() {
    let all = Fixture::new();
    let history = "git add .\nclear\ngit push\n".repeat(2)
        + "git psuh\nnosuchcmd99 x\nexport TOKEN=abc123\n: 1700000000:0;git log\necho a \\\nrm b\n";
    all.import(&history);
    all.import(&history);
    assert_eq!(
        all.habits.recent(200),
        counts(&[("git log", 1), ("git push", 2), ("git add .", 2)])
    );
    // It looks through `clear`.
    assert_eq!(all.habits.after("git add .", ""), counts(&[("git push", 2)]));
}

#[test]
fn forget_means_forget() {
    let all = Fixture::new();
    let history = "git status\n".repeat(9);
    all.import(&history);
    all.habits.forget();
    all.import(&history);
    assert_eq!(all.habits.recent(200), []);
}

#[test]
fn damaged_file_starts_afresh() {
    for text in ["{oops", "[]", "{}"] {
        let folder = Folder::new();
        folder.write("habits.json", text);
        assert_eq!(Habits::open(folder.path()).recent(200), []);
    }
}

#[test]
fn reads_the_file_of_the_python_version() {
    let folder = Folder::new();
    folder.write(
        "habits.json",
        r#"{"commands": {"make": [3, 1700000000]}, "folders": {"/x": {"make": 3}},
            "next": {"make": {"git push": 2}}, "since": 1690000000, "imported": true}"#,
    );
    let habits = Habits::open(folder.path());
    assert_eq!(habits.favourites_in("/x", 3), counts(&[("make", 3)]));
    assert_eq!(habits.after("make", "/x"), counts(&[("git push", 2)]));
}

#[test]
fn stays_a_reasonable_size() {
    let all = Fixture::new();
    for number in 0..record::MAX_COMMANDS as u64 {
        all.habits.lock().commands.insert(format!("echo {number}"), (1, number));
    }
    all.run("git status", 1);
    assert!(all.habits.recent(9999).len() < record::MAX_COMMANDS);
    assert_eq!(all.habits.recent(1), counts(&[("git status", 1)]));
}

#[test]
fn what_you_do_here_counts_more() {
    let all = Fixture::new();
    for (command, folder, times) in [("git push", "/other", 4), ("make", "/x", 3)] {
        for _ in 0..times {
            all.habits.learn(Ran { command, status: "0", folder, before: "git commit" });
        }
    }
    assert_eq!(all.habits.after("git commit", "/x"), counts(&[("make", 3), ("git push", 4)]));
    assert_eq!(all.habits.after("git commit", "/")[0].0, "git push");
}

#[test]
fn the_page_offers_aliases_for_long_favourites() {
    let all = Fixture::new();
    assert!(all.page().contains("Nothing learned yet"));
    all.run("qqtool zzstart", 12);
    let page = all.page();
    for text in ["alias qz='qqtool zzstart'", "12 commands", "WHERE YOU WORK"] {
        assert!(page.contains(text), "{text} not in {page}");
    }
}
