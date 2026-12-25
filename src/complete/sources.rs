//! Names kept in files: scripts, build targets, hosts, models.

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::shell::is_plain_name;
use crate::text::pattern;

/// Scripts people run most, offered first.
const USUAL: [&str; 4] = ["dev", "start", "build", "test"];

static TARGET: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^([A-Za-z][\w.-]*)[^\S\n]*:(?:[^=]|$)"));
static HOST: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?mi)^\s*Host\s+(.+)$"));

#[derive(Deserialize)]
struct Package {
    scripts: Map<String, Value>,
}

/// Names of the scripts in `package.json`, the usual ones first.
pub fn scripts(cwd: &Path) -> Vec<String> {
    let package = fs::read(cwd.join("package.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Package>(&bytes).ok());
    let mut names: Vec<String> = package
        .map(|package| package.scripts.into_iter().map(|(name, _)| name).collect())
        .unwrap_or_default();
    names.retain(|name| is_plain_name(name));
    names.sort_by_key(|name| USUAL.iter().position(|usual| usual == name).unwrap_or(USUAL.len()));
    names
}

/// Targets of the Makefile.
pub fn make_targets(cwd: &Path) -> Vec<String> {
    let files = ["GNUmakefile", "makefile", "Makefile"];
    let makefile = files.iter().find_map(|name| fs::read_to_string(cwd.join(name)).ok());
    let makefile = makefile.unwrap_or_default();
    TARGET.captures_iter(&makefile).map(|found| found[1].to_owned()).collect()
}

/// Hosts in your ssh settings, without patterns such as `*`.
pub fn ssh_hosts(home: &Path) -> Vec<String> {
    let config = fs::read_to_string(home.join(".ssh/config")).unwrap_or_default();
    let names = HOST
        .captures_iter(&config)
        .flat_map(|found| found[1].split_whitespace().map(str::to_owned).collect::<Vec<_>>());
    names.filter(|name| is_plain_name(name)).collect()
}

/// Models Ollama has on this Mac, newest first.
pub fn ollama_models(home: &Path) -> Vec<String> {
    let models = std::env::var_os("OLLAMA_MODELS")
        .map_or_else(|| home.join(".ollama/models"), std::path::PathBuf::from);
    let library = models.join("manifests/registry.ollama.ai/library");
    let mut found = Vec::new();
    for model in fs::read_dir(library).into_iter().flatten().flatten() {
        for tag in fs::read_dir(model.path()).into_iter().flatten().flatten() {
            let changed = tag.metadata().and_then(|data| data.modified()).ok();
            let (model, tag) = (model.file_name(), tag.file_name());
            found.push((changed, format!("{}:{}", model.display(), tag.display())));
        }
    }
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().map(|(_, name)| name).collect()
}

/// The script that turns on this folder's virtual environment.
pub fn virtual_env(cwd: &Path) -> Option<String> {
    let scripts = [".venv/bin/activate", "venv/bin/activate"];
    scripts.into_iter().find(|script| cwd.join(script).is_file()).map(str::to_owned)
}
