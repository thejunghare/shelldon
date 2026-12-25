//! What the SI is told about where you are.

use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

use crate::complete;
use crate::privacy::redact;
use crate::project::Project;
use crate::shell::{self, git};

const MAX_FILES: usize = 30;
const MAX_SCRIPTS: usize = 15;
const MAX_BRANCHES: usize = 10;

static MACOS: LazyLock<String> = LazyLock::new(|| {
    let version =
        shell::output(Command::new("sw_vers").arg("-productVersion"), Duration::from_secs(2));
    let machine = if cfg!(target_arch = "aarch64") { "arm64" } else { std::env::consts::ARCH };
    format!("macOS {} ({machine})", version.unwrap_or_default().trim())
});

/// A short description of where you are, without secrets or file names: this may go to any
/// provider.
pub(super) fn describe(cwd: &Path, home: &Path, project: &Project) -> String {
    let mut lines = vec![
        format!("OS: {}", *MACOS),
        "Shell: zsh".to_owned(),
        format!("Directory: {}", shell::shorten(cwd, home)),
    ];
    if let Some(branch) = git::current_branch(cwd) {
        lines.push(format!("Git branch: {branch}"));
    }
    if !project.kind.is_empty() {
        lines.push(format!("Project: {}", project.kind));
    }
    redact(&lines.join("\n"))
}

/// Names of files here and of git branches, for models running on this Mac only.
pub(super) fn surroundings(cwd: &Path) -> String {
    let mut names = shell::printable_names(cwd);
    names.retain(|name| !name.starts_with('.'));
    let files = if names.is_empty() { "(none)".to_owned() } else { list(&names, MAX_FILES) };
    let mut lines = vec![format!("Files here: {files}")];
    let scripts = complete::scripts(cwd);
    if !scripts.is_empty() {
        lines.push(format!("package.json scripts: {}", list(&scripts, MAX_SCRIPTS)));
    }
    let branches = git::branches(cwd);
    if !branches.is_empty() {
        lines.push(format!("Git branches: {}", list(&branches, MAX_BRANCHES)));
    }
    redact(&lines.join("\n"))
}

fn list(names: &[String], limit: usize) -> String {
    names[..names.len().min(limit)].join(", ")
}
