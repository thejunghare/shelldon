//! Ways to tell whether a command did its job.

use std::process::Command;

use super::folder::{FILES, Folder};

/// Whether all of these exist.
pub fn has(folder: &Folder, names: &[&str]) -> bool {
    names.iter().all(|name| folder.path().join(name).exists())
}

/// Whether these are gone, and nothing else is.
pub fn only_gone(folder: &Folder, names: &[&str]) -> bool {
    FILES.iter().all(|(name, _)| folder.path().join(name).exists() != names.contains(name))
}

/// Whether the output has all of `words` and none of `not`.
pub fn says(output: &str, words: &[&str], not: &[&str]) -> bool {
    words.iter().all(|word| output.contains(word)) && !not.iter().any(|word| output.contains(word))
}

/// Whether the output has this number.
pub fn number(output: &str, number: &str) -> bool {
    output.replace('/', " ").split_whitespace().any(|word| word == number)
}

/// Whether an archive holds a file.
pub fn packed(folder: &Folder, archive: &str, file: &str) -> bool {
    let list = Command::new("tar").arg("-tf").arg(folder.path().join(archive)).output().unwrap();
    String::from_utf8_lossy(&list.stdout).contains(file)
}

/// What a file held at the start.
pub fn original(name: &str) -> &'static str {
    FILES.iter().find(|file| file.0 == name).unwrap().1
}
