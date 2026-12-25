//! Hides credentials before anything leaves the machine.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;

use crate::text::pattern;

const HIDDEN: &str = "[REDACTED]";

/// Tokens recognisable by their own shape; all of the match is hidden.
const TOKENS: [&str; 12] = [
    r"sk-[A-Za-z0-9_\-]{16,}",               // Anthropic and OpenAI style keys
    r"nvapi-[A-Za-z0-9_\-]{16,}",            // NVIDIA
    r"\bgsk_[A-Za-z0-9]{20,}",               // Groq
    r"\bcsk-[A-Za-z0-9]{20,}",               // Cerebras
    r"\bfw_[A-Za-z0-9]{20,}",                // Fireworks
    r"gh[pousr]_[A-Za-z0-9]{20,}",           // GitHub
    r"AKIA[0-9A-Z]{16}",                     // AWS access key ids
    r"xox[baprs]-[A-Za-z0-9\-]{10,}",        // Slack
    r"eyJ[\w\-]{10,}\.[\w\-]{10,}\.[\w\-]+", // JSON web tokens
    r"AIza[0-9A-Za-z_\-]{35}",               // Google
    r"\b[rs]k_(?:live|test)_[A-Za-z0-9]{16,}", // Stripe
    r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|\z)",
];

/// Secrets recognisable by what stands around them: `$1` and `$2` stay, the rest is hidden.
const LABELLED: [&str; 4] = [
    // KEY=value where the name mentions a secret, also inside longer names (AWS_SECRET_ACCESS_KEY=)
    concat!(
        r"(?i)((?:password|passwd|secret|token|api[_-]?key|access[_-]?key|private[_-]?key|credential)",
        r#"[A-Za-z0-9_]*["']?\s*[=:]\s*["']?)[^\s"']+()"#
    ),
    r#"(?i)(--password[= ])[^\s"']+()"#,
    r#"(?i)(authorization:\s*(?:bearer|basic)\s+)[^\s"']+()"#,
    r"(://[^:/\s@]+:)[^@\s]+(@)", // user:pass@host in URLs
];

static PATTERNS: LazyLock<Vec<(Regex, String)>> = LazyLock::new(|| {
    let tokens = TOKENS.iter().map(|source| (pattern(source), HIDDEN.to_owned()));
    let labelled = LABELLED.iter().map(|source| (pattern(source), format!("${{1}}{HIDDEN}${{2}}")));
    tokens.chain(labelled).collect()
});

/// `text` with everything that looks like a credential replaced.
pub fn redact(text: &str) -> String {
    let mut clean = Cow::Borrowed(text);
    for (secret, replacement) in PATTERNS.iter() {
        if let Cow::Owned(changed) = secret.replace_all(&clean, replacement.as_str()) {
            clean = Cow::Owned(changed);
        }
    }
    clean.into_owned()
}

/// Whether `text` holds something [`redact`] would hide.
pub fn has_secret(text: &str) -> bool {
    PATTERNS.iter().any(|(secret, _)| secret.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_keys_and_passwords() {
        for (text, secret) in [
            ("export ANTHROPIC_API_KEY=sk-ant-api03-abcdefghijklmnop1234", "sk-ant"),
            ("export NVIDIA_API_KEY=nvapi-AbC123xyz_456-defghijklmnop", "nvapi-AbC"),
            ("git clone https://bob:hunter2@github.com/a/b", "hunter2"),
            ("mysql --password=s3cret -u root", "s3cret"),
            (r#"curl -H "Authorization: Bearer abc.def""#, "abc.def"),
            ("AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI/K7MDENG/bPxRfiCY", "wJalr"),
            ("export GITHUB_TOKEN=abc123def456", "abc123"),
            (r#"DB_PASSWORD="hunter2""#, "hunter2"),
            ("key=AIzaSyD-abcdefghijklmnopqrstuvwxyz12345", "AIzaSyD"),
            (
                "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1\n-----END OPENSSH PRIVATE KEY-----",
                "b3BlbnNz",
            ),
        ] {
            let clean = redact(text);
            assert!(!clean.contains(secret), "{clean}");
            assert!(clean.contains(HIDDEN) && has_secret(text), "{clean}");
        }
    }

    #[test]
    fn hides_provider_keys_on_their_own() {
        for prefix in ["gsk_", "csk-", "fw_"] {
            let key = format!("{prefix}{}", "A1b2".repeat(8));
            assert!(!redact(&format!("curl -H {key}")).contains(&key), "{key}");
        }
    }

    #[test]
    fn leaves_normal_commands_alone() {
        for command in ["ls -la", "git status", "find . -name '*.log'"] {
            assert_eq!(redact(command), command);
            assert!(!has_secret(command));
        }
    }

    #[test]
    fn keeps_what_stands_around_a_secret() {
        assert_eq!(redact("https://bob:pw@x.y"), "https://bob:[REDACTED]@x.y");
        assert_eq!(redact("mysql --password=pw -u me"), "mysql --password=[REDACTED] -u me");
    }
}
