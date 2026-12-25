//! What a project says about itself.

use std::sync::LazyLock;

use regex::Regex;

use super::Listing;
use crate::text::pattern;

static LINK_OR_TAG: LazyLock<Regex> = LazyLock::new(|| pattern(r"\[([^\]]*)\]\([^)]*\)|<[^>]*>"));
static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| pattern(r"[.!?]\s"));

/// The first sentence of prose in the README.
pub(super) fn first_sentence(here: &Listing<'_>) -> Option<String> {
    let is_readme = |name: &&String| {
        matches!(name.to_lowercase().as_str(), "readme.md" | "readme" | "readme.txt")
    };
    let name = here.names.iter().filter(is_readme).min()?;
    let mut in_code = false;
    here.read(name).lines().map(str::trim).find_map(|line| {
        if line.starts_with("```") {
            in_code = !in_code;
            return None;
        }
        let is_prose =
            line.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '*' | '_'));
        if in_code || !is_prose { None } else { sentence(line) }
    })
}

/// The first sentence of a line, without markup; `None` when it's too short to say much.
fn sentence(line: &str) -> Option<String> {
    let text = LINK_OR_TAG.replace_all(line, "$1").replace(['*', '_', '`'], "");
    let text = text.trim();
    if text.split_whitespace().count() < 3 {
        return None;
    }
    let end = SENTENCE_END.find(text).map_or(text.len(), |end| end.start() + 1);
    Some(text[..end].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_one_clean_sentence() {
        let line = "**Shop** is a [small](https://x.y) shop. It sells `tea`.";
        assert_eq!(sentence(line).as_deref(), Some("Shop is a small shop."));
        assert_eq!(sentence("Build status"), None);
    }
}
