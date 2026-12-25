use super::*;
use crate::text::{Theme, width};

const PLAIN: fn() -> Theme = || Theme::new(false);

fn items() -> Vec<Item> {
    let in_section = |value: &str, note: &str, section: &str, mark: &str| Item {
        section: section.into(),
        mark: mark.into(),
        ..Item::new(value, note)
    };
    let mut items = vec![
        in_section("npm start", "9×", "Often", ""),
        in_section("git status", "3×", "Often", ""),
        in_section("rm -r start", "", "Recent", "⚠︎"),
    ];
    items.extend((0..20).map(|number| Item::new(format!("echo {number}"), "")));
    items
}

fn press(menu: &mut Menu, input: &str) -> Option<Outcome> {
    Key::read_all(input).into_iter().map(|key| menu.press(key)).last().flatten()
}

fn values(menu: &Menu) -> Vec<&str> {
    menu.shown().map(|item| item.value.as_str()).collect()
}

#[test]
fn moving_and_choosing() {
    let mut menu = Menu::new("What next?", items(), "");
    let taken = press(&mut menu, "\x1b[B\r");
    assert_eq!(taken, Some(Outcome::Taken("git status".into())));
    press(&mut menu, "\x1b[A\x1bOA");
    assert_eq!(menu.picked().unwrap().value, "echo 19"); // wraps around
    assert_eq!(press(&mut menu, "\x1b"), Some(Outcome::Closed));
}

#[test]
fn filtering() {
    let mut menu = Menu::new("What next?", items(), "sta");
    press(&mut menu, "rt");
    assert_eq!(values(&menu), ["npm start", "rm -r start"]);
    press(&mut menu, "zzz");
    assert!(menu.draw(PLAIN(), 80, 9).join("\n").contains("Nothing matches"));
    assert_eq!(press(&mut menu, "\r"), None); // nothing to take
    press(&mut menu, "\x15");
    assert_eq!(menu.shown().len(), 23);
    assert_eq!(press(&mut menu, "\x7f"), Some(Outcome::Closed));
}

#[test]
fn matches_at_the_start_come_first() {
    let menu = Menu::new("", vec![Item::new("npm git", ""), Item::new("git log", "")], "git");
    assert_eq!(values(&menu), ["git log", "npm git"]);
}

#[test]
fn frame_is_straight_at_any_width() {
    let mut all = items();
    all.push(Item::new(format!("echo 日本語 {}", "x".repeat(200)), "a very long note ".repeat(9)));
    for query in ["", "echo", "日本"] {
        for columns in [20, 40, 61, 84, 200] {
            let mut menu = Menu::new("What next?", all.clone(), query);
            let count = menu.shown().len();
            for _ in 0..count {
                let lines = menu.draw(Theme::new(true), columns, 9);
                let first = width(&lines[0]);
                assert!(first <= columns.max(40));
                assert!(lines.iter().all(|line| width(line) == first), "{query} {columns}");
                assert!(lines.join("\n").contains('▌')); // the picked line is on screen
                menu.press(Key::Down);
            }
        }
    }
}

#[test]
fn no_colour_when_it_is_off() {
    assert!(!Menu::new("x", items(), "").draw(PLAIN(), 80, 9).join("").contains('\x1b'));
}

#[test]
fn input_splits_into_keys() {
    let keys = Key::read_all("a\x1b[B\x1bOAé\r\x1b[1;3C\x1b");
    let want =
        [Key::Char('a'), Key::Down, Key::Up, Key::Char('é'), Key::Take, Key::Other, Key::Close];
    assert_eq!(keys, want);
}
