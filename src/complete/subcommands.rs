//! Subcommands of common tools, most used first: `git s` should offer status, not
//! send-email.

/// The subcommands that can follow `family`, such as `git` or `docker compose`.
pub fn subcommands(family: &str) -> Option<&'static [&'static str]> {
    Some(match family {
        "git" => &[
            "status",
            "add",
            "commit",
            "push",
            "pull",
            "checkout",
            "switch",
            "branch",
            "log",
            "diff",
            "merge",
            "clone",
            "fetch",
            "stash",
            "rebase",
            "restore",
            "reset",
            "remote",
            "init",
            "config",
            "show",
            "tag",
            "cherry-pick",
            "revert",
            "rm",
            "mv",
            "blame",
            "worktree",
            "bisect",
            "clean",
            "reflog",
            "describe",
            "grep",
        ],
        "npm" => &[
            "install",
            "run",
            "start",
            "test",
            "init",
            "update",
            "uninstall",
            "publish",
            "outdated",
            "audit",
            "exec",
            "list",
        ],
        "pnpm" => {
            &["install", "run", "add", "dev", "build", "start", "test", "update", "remove", "exec"]
        }
        "yarn" => &["install", "add", "dev", "build", "start", "test", "remove", "upgrade", "run"],
        "bun" => &["install", "run", "add", "dev", "build", "test", "remove", "init"],
        "docker" => &[
            "ps", "run", "build", "compose", "images", "exec", "logs", "pull", "push", "stop",
            "start", "restart", "inspect", "network", "volume", "login", "info", "version",
        ],
        "docker compose" => &[
            "up", "down", "ps", "logs", "build", "exec", "run", "restart", "stop", "start", "pull",
            "config",
        ],
        "brew" => &[
            "install",
            "update",
            "upgrade",
            "list",
            "search",
            "info",
            "uninstall",
            "services",
            "cleanup",
            "doctor",
            "outdated",
            "tap",
        ],
        "brew services" => &["list", "start", "stop", "restart"],
        "pip" | "pip3" => &["install", "list", "freeze", "show", "uninstall"],
        "uv" => &["run", "add", "sync", "init", "venv", "pip", "remove", "lock", "tool", "python"],
        "cargo" => &[
            "run", "build", "test", "check", "add", "new", "clippy", "fmt", "update", "init",
            "install",
        ],
        "go" => &["run", "build", "test", "mod", "get", "install", "fmt", "vet", "version"],
        "ollama" => &["run", "list", "pull", "ps", "serve", "show", "stop", "rm", "create"],
        "gh" => &["pr", "issue", "repo", "auth", "run", "browse", "release", "workflow"],
        "gh pr" => &["create", "view", "list", "checkout", "status", "merge", "diff"],
        "ait" => &[
            "status", "models", "suggest", "use", "doctor", "update", "explain", "why", "restart",
            "start", "stop", "key", "log",
        ],
        "ait suggest" => &["on", "history", "off"],
        _ => return None,
    })
}

/// Whether `name` can follow `family`; false for families this module doesn't know.
pub fn is_subcommand(family: &str, name: &str) -> bool {
    subcommands(family).is_some_and(|known| known.contains(&name))
}
