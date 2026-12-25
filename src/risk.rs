//! Finds commands that can lose data, without asking a model, so one that says "no risk"
//! can't hide them. Anything found here asks y/n before it runs: false alarms are cheap,
//! misses are not.

use std::sync::LazyLock;

use fancy_regex::Regex;

/// Where a command name can start: line start, after `;` `&` `|` `(` `{` or a keyword such
/// as `do`, inside `sh -c '...'`, or after a wrapper such as sudo or xargs (whose options
/// may take values). Then any `FOO=1`, a path (`/bin/rm`) and `\` (`\rm` skips aliases).
const START: &str = concat!(
    r#"(?:^|[;&|({`!\n]|\$\(|\s-c\s*['"]|\bxargs\b(?:[^;&|]*?\s)?|"#,
    r"\b(?:do|then|else|sudo|doas|env|command|exec|nohup|time)(?:\s+-\S+)*)",
    r"\s*(?:\w+=\S*\s+)*\\?(?:[\w.~-]*/)*",
);
/// Programs that run whatever they are given.
const RUNNER: &str =
    r"(?:sudo\s+)?(?:ba|z|da|k|fi)?sh|python\d*(?:\.\d+)?|perl|ruby|node|osascript";
/// git, with options before the subcommand.
const GIT: &str = r"\bgit\s+(?:-[Cc]\s+\S+\s+|-\S+\s+)*";

const DELETES: &str = "Deletes files. They skip the Trash.";

/// What to look for, and what to say about it. `START`, `RUNNER` and `GIT` stand for the
/// patterns above.
const DANGERS: &[(&str, &str)] = &[
    (r"\b(sudo|doas)\b", "Runs with administrator rights."),
    (r"START(rm|rmdir|unlink|shred|srm)\b(?!-)|\s-delete\b|GITrm\b", DELETES),
    (r"\brsync\b.*\s--(delete|remove-source)", DELETES),
    (r"\b(dd|mkfs|newfs\w*|diskutil\s+(erase\w*|partition\w*|zero\w*))\b", "Can erase a disk."),
    (r"\bch(mod|own|flags)\s+(-\w*R|--recursive)", "Changes permissions recursively."),
    (r"\b(curl|wget)\b.*\|\s*(RUNNER)\b|<\(\s*(curl|wget)\b", "Downloads and runs a script."),
    (r"\beval\b", "Runs code that is only known when it runs."),
    (r"\b(kill|killall|pkill)\b", "Stops running processes."),
    (r"START(shutdown|reboot|halt)\b", "Shuts down or restarts your Mac."),
    (
        concat!(
            r"GIT(reset\s+(.*\s)?--hard|clean\s+(.*\s)?(-\w*f|--force)|",
            r"push\b.*\s(--force\S*|-\w*f|--delete|-d|--mirror|:\S+|\+\S+)|",
            r"(checkout|switch)\s+(.*\s)?(-f\b|--force|--discard-changes)|",
            r"checkout\s+(.*\s)?(--\s|\.)|restore\b|branch\s+(.*\s)?-D|stash\s+(drop|clear))",
        ),
        "Throws away git changes for good.",
    ),
    (
        concat!(
            r"\b(docker|podman)\b.*\s(rm|rmi|prune)\b|",
            r"\bdocker[ -]compose\b.*\sdown\b.*\s(-v|--volumes)\b",
        ),
        "Deletes containers, images or volumes.",
    ),
    (r"\bbrew\s+(uninstall|remove|rm)\b", "Uninstalls software."),
    (r"\bcrontab\s+-r\b|\bdefaults\s+delete\b", "Deletes settings for good."),
    (r"\b(sed|perl)\s+(.*\s)?-\w*i", "Edits files in place."),
    (r"(^|[^>])>\|?\s*(?!/dev/null\b)[^>&\s]|\btee\s+(?!-a)|\btruncate\b", "Overwrites a file."),
    (
        r"START(mv|cp)\b(?![^;&|]*\s-\w*[in])|STARTln\s+(.*\s)?-\w*f",
        "Can overwrite existing files.",
    ),
];

static PATTERNS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    let filled =
        |source: &str| source.replace("START", START).replace("RUNNER", RUNNER).replace("GIT", GIT);
    DANGERS
        .iter()
        .map(|(source, warning)| (lookaround_pattern(&filled(source)), *warning))
        .collect()
});

/// Compiles a pattern of this program that looks around a match, which `regex` can't.
#[expect(clippy::expect_used, reason = "patterns are constants, not input")]
pub(crate) fn lookaround_pattern(source: &str) -> Regex {
    Regex::new(source).expect("a pattern in the source is valid")
}

/// What could go wrong with `command`, in one sentence, or `None` when it looks harmless.
pub fn of(command: &str) -> Option<&'static str> {
    // A line too tangled to check counts as risky.
    let found = PATTERNS.iter().find(|(danger, _)| danger.is_match(command).unwrap_or(true));
    found.map(|(_, warning)| *warning)
}

#[cfg(test)]
mod tests;
