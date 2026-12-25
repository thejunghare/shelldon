//! Python projects: which framework, and whether the virtual environment is ready.

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::kinds::NOT_INSTALLED;
use super::{Listing, Project, Step};
use crate::{shell, text::pattern};

/// Any of these makes a folder a Python project.
pub(super) const FILES: [&str; 4] = ["pyproject.toml", "requirements.txt", "manage.py", "uv.lock"];

const FRAMEWORKS: [(&str, &str); 5] = [
    ("django", "Django"),
    ("fastapi", "FastAPI"),
    ("flask", "Flask"),
    ("streamlit", "Streamlit"),
    ("jupyter", "Jupyter"),
];

/// The one line needed from `pyproject.toml` isn't worth a TOML parser.
static DESCRIPTION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(?m)^description\s*=\s*(?:"(.+?)"|'(.+?)')\s*$"#));

/// The project, and what it still needs. `active` is the shell's virtual environment.
pub(super) fn read(here: &Listing<'_>, active: Option<&Path>) -> Project {
    let pyproject = here.read("pyproject.toml");
    let needs = (pyproject.clone() + "\n" + &here.read("requirements.txt")).to_lowercase();
    let mut words = needs.split(|c: char| !c.is_alphanumeric() && c != '_').collect::<Vec<_>>();
    words.sort_unstable();
    let framework = FRAMEWORKS.iter().find(|(name, _)| words.binary_search(name).is_ok());
    let framework = framework.map_or("Python", |(_, label)| label);
    let uv = here.has("uv.lock");

    let steps = setup_step(here, uv, active).into_iter().chain(run_step(here, uv, framework));
    let about = DESCRIPTION.captures(&pyproject).and_then(|c| c.get(1).or_else(|| c.get(2)));
    Project {
        kind: format!("{framework} project{}", if uv { " (uv)" } else { "" }),
        about: about.map(|found| found.as_str().to_owned()).unwrap_or_default(),
        steps: steps.collect(),
        scripts: Vec::new(),
    }
}

/// The next thing to do before it can run, if any.
fn setup_step(here: &Listing<'_>, uv: bool, active: Option<&Path>) -> Option<Step> {
    let Some(folder) = here.find(&[".venv", "venv"]) else {
        return Some(if uv {
            Step::setup("uv sync", NOT_INSTALLED)
        } else {
            Step::setup("python3 -m venv .venv", "It has no virtual environment yet")
        });
    };
    let venv = here.folder.join(folder);
    if uv {
        None // `uv run` turns the environment on by itself
    } else if !active.is_some_and(|active| shell::same_place(active, &venv)) {
        let turn_on = format!("source {folder}/bin/activate");
        Some(Step::setup(turn_on, "Its virtual environment is off"))
    } else if here.has("requirements.txt") && !has_packages(&venv) {
        Some(Step::setup("pip install -r requirements.txt", NOT_INSTALLED))
    } else {
        None
    }
}

fn run_step(here: &Listing<'_>, uv: bool, framework: &str) -> Option<Step> {
    let python = if uv { "uv run" } else { "python" };
    if here.has("manage.py") {
        return Some(Step::new(format!("{python} manage.py runserver"), "Start it"));
    }
    let main = here.find(&["main.py", "app.py"])?;
    if framework == "Streamlit" {
        let prefix = if uv { "uv run " } else { "" };
        return Some(Step::new(format!("{prefix}streamlit run {main}"), "Start it"));
    }
    Some(Step::new(format!("{python} {main}"), "Run it"))
}

/// Whether a virtual environment holds more than the pip it was created with.
fn has_packages(venv: &Path) -> bool {
    let versions = fs::read_dir(venv.join("lib")).into_iter().flatten().flatten();
    let packages = versions
        .flat_map(|version| {
            fs::read_dir(version.path().join("site-packages")).into_iter().flatten()
        })
        .flatten();
    packages.filter_map(|package| package.file_name().into_string().ok()).any(|name| {
        name.ends_with(".dist-info")
            && !name.starts_with("pip-")
            && !name.starts_with("setuptools-")
    })
}
