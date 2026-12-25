//! Paths as people type them and as programs need them.

use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::text;

/// `~/x` as a full path; anything else unchanged.
pub fn expand(typed: &str, home: &Path) -> PathBuf {
    match typed.strip_prefix('~') {
        Some("") => home.to_owned(),
        Some(rest) if rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(typed),
    }
}

/// What `typed` means in the folder `cwd`.
pub fn absolute(typed: &str, cwd: &Path, home: &Path) -> PathBuf {
    cwd.join(expand(typed, home))
}

/// A path with your home folder written as `~`.
pub fn shorten(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// How to get to `path` from the folder `from`; both must be full paths without `..`.
pub fn relative(path: &Path, from: &Path) -> PathBuf {
    let shared = path.components().zip(from.components()).take_while(|(a, b)| a == b).count();
    let up = from.components().skip(shared).map(|_| Component::ParentDir);
    let way: PathBuf = up.chain(path.components().skip(shared)).collect();
    if way.as_os_str().is_empty() { PathBuf::from(".") } else { way }
}

/// Whether two paths lead to the same place, through any links.
pub fn same_place(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Names in a folder that can be shown on a terminal, sorted; none if it can't be read.
pub fn printable_names(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let names = entries.flatten().filter_map(|entry| entry.file_name().into_string().ok());
    let mut names: Vec<String> = names.filter(|name| text::is_printable(name)).collect();
    names.sort_unstable();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_is_a_tilde() {
        let home = Path::new("/Users/me");
        assert_eq!(expand("~/x", home), Path::new("/Users/me/x"));
        assert_eq!(expand("~you/x", home), Path::new("~you/x"));
        assert_eq!(shorten(Path::new("/Users/me/shop"), home), "~/shop");
        assert_eq!(shorten(Path::new("/Users/me"), home), "~");
        assert_eq!(shorten(Path::new("/Users/melon"), home), "/Users/melon");
    }

    #[test]
    fn relative_paths_go_up_and_down() {
        let way = |path: &str, from: &str| relative(Path::new(path), Path::new(from));
        assert_eq!(way("/a/README.md", "/a/web"), Path::new("../README.md"));
        assert_eq!(way("/a/b/c", "/a"), Path::new("b/c"));
        assert_eq!(way("/a", "/a"), Path::new("."));
    }
}
