//! Suggestions from what's really on disk.

use std::fs;
use std::path::Path;

use crate::testing::Folder;

struct Repo(Folder);

impl Repo {
    fn new() -> Self {
        let folder = Folder::new();
        folder.write("README.md", "a");
        folder.write("app.py", "");
        folder.write("my notes.txt", "");
        folder.write("frontend/index.html", "");
        folder.write("Makefile", "build: x\n\tcc\nV := 1\n");
        folder.write("package.json", r#"{"scripts": {"lint": "l", "build": "b", "dev": "d"}}"#);
        folder.git(&["init", "-b", "main"]);
        folder.git(&["add", "."]);
        folder.git(&["commit", "-m", "x"]);
        folder.git(&["branch", "feature/lightmode"]);
        Self(folder)
    }

    fn check(&self, cases: &[(&str, &str)]) {
        for (typed, want) in cases {
            assert_eq!(complete(typed, self.0.path()), *want, "{typed:?}");
        }
    }
}

fn complete(typed: &str, cwd: &Path) -> String {
    super::complete(typed, cwd, Path::new("/no/home")).unwrap_or_default()
}

#[test]
fn git_subcommands_and_branches() {
    Repo::new().check(&[
        ("git com", "mit"),
        ("git s", "tatus"),
        ("git ", "status"),
        ("git zz", ""),
        ("git switch ", "feature/lightmode"),
        ("git merge fea", "ture/lightmode"),
        ("git switch -c fea", ""),
        ("git push origin ", "main"),
        ("git commit ", "-m \""),
    ]);
}

#[test]
fn git_follows_the_state_of_the_repo() {
    let repo = Repo::new();
    repo.0.write("README.md", "changed");
    repo.check(&[
        ("git ", "add ."),
        ("git add ", "README.md"),
        ("git add R", "EADME.md"),
        ("git diff ", "README.md"),
        ("git restore ", ""),
        ("git restore REA", "DME.md"),
        ("git restore --staged ", ""),
    ]);
    assert_eq!(complete("git add ", &repo.0.path().join("frontend")), "../README.md");
    repo.0.git(&["add", "."]);
    repo.check(&[
        ("git ", "commit -m \""),
        ("git add ", ""),
        ("git restore --staged ", "README.md"),
    ]);
}

#[test]
fn files_and_scripts() {
    Repo::new().check(&[
        ("cd fr", "ontend/"),
        ("cd ", "frontend/"),
        ("cd READ", ""),
        ("cat READ", "ME.md"),
        ("cat frontend/", "index.html"),
        ("cat my", "\\ notes.txt"),
        ("python ", "app.py"),
        ("npm run ", "dev"),
        ("npm run b", "uild"),
        ("make ", "build"),
        ("ls | git com", "mit"),
    ]);
}

#[test]
fn stays_quiet_when_unsure() {
    Repo::new().check(&[
        ("cat ", ""),
        ("rm READ", ""),
        ("cat README.md", ""),
        ("cat \"READ", ""),
        ("cat $HOME/R", ""),
        ("cd nope/x", ""),
        ("gi", ""),
        ("", ""),
    ]);
}

#[test]
fn nothing_outside_a_repo() {
    let empty = Folder::new();
    for typed in ["git switch ", "git add ", "git push origin ", "npm run ", "make "] {
        assert_eq!(complete(typed, empty.path()), "", "{typed:?}");
    }
}

#[test]
fn reads_ahead_while_typing_cd() {
    let folder = Folder::new();
    let package = r#"{"dependencies": {"a": "1"}, "scripts": {"dev": "d"}}"#;
    folder.write("shop/package.json", package);
    assert_eq!(complete("cd sh", folder.path()), "op/");
    assert_eq!(complete("cd shop", folder.path()), " && npm install");
}

#[test]
fn branch_names_cannot_smuggle_commands() {
    let folder = Folder::new();
    folder.write("a", "1");
    folder.git(&["init", "-b", "main"]);
    folder.git(&["add", "."]);
    folder.git(&["commit", "-m", "x"]);
    folder.git(&["branch", "x;$(id)"]);
    assert_eq!(complete("git switch ", folder.path()), "");
}

#[test]
fn names_kept_in_files() {
    let home = Folder::new();
    home.write(".ssh/config", "Host shop *.internal\n  User me\nhost blog\n");
    home.write(".ollama/models/manifests/registry.ollama.ai/library/llama3.2/3b", "{}");
    let from_home = |typed| super::complete(typed, home.path(), home.path()).unwrap_or_default();
    assert_eq!(from_home("ssh b"), "log");
    assert_eq!(from_home("ollama run "), "llama3.2:3b");
    fs::create_dir_all(home.path().join(".venv/bin")).unwrap();
    home.write(".venv/bin/activate", "");
    assert_eq!(from_home("source "), ".venv/bin/activate");
}
