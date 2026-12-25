//! The rest of a file or folder name.

use std::fs::{self, DirEntry};
use std::path::Path;
use std::time::SystemTime;

use super::only;
use crate::{shell, text};

/// Huge folders aren't sorted through on every keystroke.
const MAX_ENTRIES: usize = 2000;

/// Which names fit the command being typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// Every file and folder.
    Anything,
    /// Folders only.
    Folders,
    /// Files with one of these endings, and folders on the way to them.
    Ending(&'static [&'static str]),
}

/// Where names are looked up.
#[derive(Debug, Clone, Copy)]
pub struct Folder<'a> {
    /// The folder the shell is in.
    pub cwd: &'a Path,
    /// What `~` stands for.
    pub home: &'a Path,
}

struct Found {
    changed: SystemTime,
    name: String,
    is_folder: bool,
}

impl Folder<'_> {
    /// What to add to `current` to reach the newest file that continues it; folders end
    /// in `/`.
    pub fn complete(&self, current: &str, wanted: Wanted) -> Option<String> {
        let (folder, start) = match current.rfind('/') {
            Some(slash) => current.split_at(slash + 1),
            None => ("", current),
        };
        let mut found = Vec::new();
        for (count, entry) in
            fs::read_dir(shell::absolute(folder, self.cwd, self.home)).ok()?.enumerate()
        {
            if count >= MAX_ENTRIES {
                return None;
            }
            found.extend(entry.ok().and_then(|entry| look_at(&entry, start, wanted)));
        }
        if found.iter().any(|file| file.name == start) {
            return None; // already a complete name
        }
        found.sort_by(|a, b| (b.changed, &b.name).cmp(&(a.changed, &a.name)));
        let names: Vec<_> = found
            .into_iter()
            .map(|file| if file.is_folder { file.name + "/" } else { file.name })
            .collect();
        only(&names, start).map(|rest| shell::escape(&rest).into_owned())
    }
}

/// An entry of a folder, if it continues `start` and is wanted.
fn look_at(entry: &DirEntry, start: &str, wanted: Wanted) -> Option<Found> {
    let name = entry.file_name().into_string().ok()?;
    let hidden = name.starts_with('.') && start.is_empty();
    if !name.starts_with(start) || hidden || !text::is_printable(&name) {
        return None;
    }
    let is_folder = entry.path().is_dir();
    let fits = match wanted {
        Wanted::Anything => true,
        Wanted::Folders => is_folder,
        // "python " wants the script, not a folder
        Wanted::Ending(_) if is_folder => !start.is_empty(),
        Wanted::Ending(endings) => endings.iter().any(|ending| name.ends_with(ending)),
    };
    let changed = entry.metadata().and_then(|data| data.modified()).ok()?;
    fits.then_some(Found { changed, name, is_folder })
}

/// Endings of the files a command runs or opens.
pub fn endings_for(command: &str) -> Option<&'static [&'static str]> {
    Some(match command {
        "python" | "python3" => &[".py"],
        "node" => &[".js", ".mjs", ".cjs", ".ts"],
        "bash" | "sh" => &[".sh"],
        "zsh" => &[".sh", ".zsh"],
        "ruby" => &[".rb"],
        "unzip" => &[".zip"],
        _ => return None,
    })
}
