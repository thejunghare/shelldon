//! Words on a command line, and names that may become one.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;

use crate::text::pattern;

static PLAIN_NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[\w@%+=:,./][\w@%+=:,./-]*$"));
static SPECIAL: LazyLock<Regex> = LazyLock::new(|| pattern(r#"[\s"'`$*?\[\]{}()<>\\#!&;|]"#));

/// Whether a name found on disk can go on a command line as it is. Branches and scripts
/// come from whoever wrote the project, and may hold `;` or `$(...)`.
pub fn is_plain_name(name: &str) -> bool {
    PLAIN_NAME.is_match(name) && !name.ends_with('\n')
}

/// A file name with a backslash before every character the shell would act on.
pub fn escape(name: &str) -> Cow<'_, str> {
    SPECIAL.replace_all(name, r"\$0")
}

/// A folder to `cd` to, quoted if needed; a leading `~` stays readable to the shell.
pub fn quote_path(path: &str) -> String {
    if path.starts_with('~') {
        return path.to_owned();
    }
    shlex::try_quote(path).map_or_else(|_| escape(path).into_owned(), Cow::into_owned)
}

/// The words of a command line the way the shell sees them, or split at spaces when a
/// quote is still open.
pub fn split(line: &str) -> Vec<String> {
    shlex::split(line).unwrap_or_else(|| line.split_whitespace().map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_could_smuggle_a_command_are_not_plain() {
        for name in ["feature/light-mode", "v1.2", "a@b"] {
            assert!(is_plain_name(name), "{name}");
        }
        for name in ["x;$(id)", "-rf", "a b", "", "x\n"] {
            assert!(!is_plain_name(name), "{name:?}");
        }
    }

    #[test]
    fn special_characters_are_escaped() {
        assert_eq!(escape("my notes (1).txt"), r"my\ notes\ \(1\).txt");
        assert_eq!(quote_path("my shop"), "'my shop'");
        assert_eq!(quote_path("~/my"), "~/my");
    }

    #[test]
    fn lines_split_like_in_the_shell() {
        assert_eq!(split("git commit -m 'a b'"), ["git", "commit", "-m", "a b"]);
        assert_eq!(split("echo 'open quote"), ["echo", "'open", "quote"]);
    }
}
