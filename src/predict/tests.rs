use super::*;
use crate::Env;
use crate::habits::Ran;
use crate::menu::Item;
use crate::protocol::FIELD;
use crate::testing::Folder;

const PACKAGE: &str = r#"{"dependencies": {"a": "1"}, "scripts": {"dev": "d", "start": "s"}}"#;

struct Fixture {
    work: Folder,
    _home: Folder,
    config: Config,
    habits: Habits,
}

impl Fixture {
    fn new() -> Self {
        let home = Folder::new();
        let config = Config::new(Env::from([("HOME", home.path().to_str().unwrap())]));
        let habits = Habits::open(&config.cache_dir);
        Self { work: Folder::new(), _home: home, config, habits }
    }

    fn sources(&self) -> Sources<'_> {
        Sources { config: &self.config, habits: &self.habits }
    }

    fn after(&self, last: &str, status: &str) -> String {
        self.predict(last, status, false)
    }

    fn on_entering(&self) -> String {
        self.predict("cd x", "0", true)
    }

    fn predict(&self, last: &str, status: &str, entered: bool) -> String {
        let moment = Moment { cwd: self.work.path(), last, status, venv: None, entered };
        predict(self.sources(), moment).unwrap_or_default()
    }

    fn learn(&self, command: &str, before: &str, times: usize) {
        let folder = self.work.path().to_str().unwrap();
        for _ in 0..times {
            self.habits.learn(Ran { command, status: "0", folder, before });
        }
    }

    fn reply(&self, fields: [&str; 7]) -> String {
        reply(self.sources(), &fields.join(&FIELD.to_string()), self.work.path())
    }
}

#[test]
fn follows_the_git_cycle() {
    let all = Fixture::new();
    let git = |args: &[&str]| all.work.git(args);
    all.work.write("a", "1");
    git(&["init", "-b", "main"]);
    assert_eq!(all.after("git init", "0"), "git add .");
    git(&["add", "."]);
    assert_eq!(all.after("git add .", "0"), "git commit -m \"");
    git(&["commit", "-m", "x"]);
    assert_eq!(all.after("git commit -m x", "0"), ""); // nowhere to push
    git(&["remote", "add", "origin", "/nowhere"]);
    assert_eq!(all.after("git commit -m x", "0"), "git push -u origin main");
    assert_eq!(all.after("git push", "128"), "git push -u origin main");
}

#[test]
fn new_folders_and_failures() {
    let all = Fixture::new();
    all.work.folder("shop");
    all.work.folder("my shop");
    for (last, status, want) in [
        ("mkdir -p shop", "0", "cd shop"),
        ("mkdir 'my shop'", "0", "cd 'my shop'"),
        ("mkdir gone", "0", ""),
        ("git clone https://x.y/me/shop.git", "0", "cd shop"),
        ("git clone https://x.y/me/other shop", "0", "cd shop"),
        ("nosuch", "127", "why"),
        ("grep x y", "1", ""),
        ("top", "130", ""),
    ] {
        assert_eq!(all.after(last, status), want, "{last}");
    }
}

#[test]
fn the_project_on_entering_and_after_setup() {
    let all = Fixture::new();
    all.work.write("package.json", PACKAGE);
    assert_eq!(all.on_entering(), "npm install");
    assert_eq!(all.after("ls", "0"), ""); // not after everything
    all.work.folder("node_modules");
    assert_eq!(all.after("npm install", "0"), "npm run dev");
}

#[test]
fn habits_are_offered_unless_risky_or_gone() {
    let all = Fixture::new();
    for (command, times) in [("rm -r dist", 9), ("cd gone", 8), ("clear", 7), ("git status", 2)] {
        all.learn(command, "npm test", times);
    }
    assert_eq!(all.after("npm test", "0"), "git status");
    assert_eq!(all.after("npm start", "0"), "");
}

#[test]
fn what_you_do_in_a_folder_wins_once_it_is_set_up() {
    let all = Fixture::new();
    all.work.write("package.json", PACKAGE);
    all.learn("npm start", "", 3);
    assert_eq!(all.on_entering(), "npm install");
    all.work.folder("node_modules");
    assert_eq!(all.on_entering(), "npm start");
}

#[test]
fn learns_only_when_told_where_history_is() {
    let all = Fixture::new();
    let folder = all.work.path().to_str().unwrap();
    all.reply(["0", "npm test", "", "", "", folder, ""]);
    assert_eq!(all.habits.summary().total, 0);
    all.reply(["0", "npm test", "", "", "/no/history", folder, ""]);
    assert_eq!(all.habits.favourites_in(folder, 1), [("npm test".to_owned(), 1)]);
}

#[test]
fn the_hint_comes_only_on_entering() {
    let all = Fixture::new();
    all.work.write("package.json", "{}");
    assert_eq!(all.reply(["0", "cd x", "", "1", "", "", ""]), "\x1fNode project (npm)");
    assert_eq!(all.reply(["0", "cd x", "", "0", "", "", ""]), "\x1f");
}

#[test]
fn looks_through_commands_that_say_nothing() {
    let all = Fixture::new();
    all.learn("git push", "git commit", 2);
    assert_eq!(all.reply(["0", "clear", "", "0", "", "", "git commit"]), "git push\x1f");
}

#[test]
fn the_menu_groups_and_marks_commands() {
    let all = Fixture::new();
    all.work.write("Makefile", "");
    for (command, times) in [("git status", 3), ("rm old.txt", 2), ("cd gone", 5)] {
        all.learn(command, "", times);
    }
    let items = Item::decode_all(&menu(all.sources(), "\x1f\x1f", all.work.path()));
    let find = |value: &str| items.iter().find(|item| item.value == value);
    assert_eq!(find("make").unwrap().section, "Next");
    assert_eq!(find("rm old.txt").unwrap().mark, "⚠︎");
    assert_eq!(find("git status").unwrap().mark, "");
    assert!(find("cd gone").is_none());
}
