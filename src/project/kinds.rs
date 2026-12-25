//! Recognises projects by the files they keep.

use std::path::Path;

use super::{Listing, Project, Step, node, python};

pub(super) const NOT_INSTALLED: &str = "Packages aren't installed yet";
const COMPOSE_FILES: [&str; 4] =
    ["compose.yaml", "compose.yml", "docker-compose.yml", "docker-compose.yaml"];

/// The project in a folder, by the first kind that fits.
pub(super) fn recognise(here: &Listing<'_>, venv: Option<&Path>) -> Project {
    if here.has("package.json") {
        node::read(here).unwrap_or_default()
    } else if here.has_any(&python::FILES) {
        python::read(here, venv)
    } else {
        by_file(here)
    }
}

/// Kinds that need no look inside their files.
fn by_file(here: &Listing<'_>) -> Project {
    let test = "Run the tests";
    if here.has("Cargo.toml") {
        let runs = here.folder.join("src/main.rs").is_file();
        let run = runs.then(|| Step::new("cargo run", "Build and run it"));
        with_optional("Rust project", run, Step::new("cargo test", test))
    } else if here.has("go.mod") {
        let run = here.has("main.go").then(|| Step::new("go run .", "Run it"));
        with_optional("Go project", run, Step::new("go test ./...", test))
    } else if here.has("pubspec.yaml") {
        let get = !here.has(".dart_tool");
        let get = get.then(|| Step::setup("flutter pub get", NOT_INSTALLED));
        with_optional("Flutter project", get, Step::new("flutter run", "Run it"))
    } else if here.has("Package.swift") {
        let steps = vec![Step::new("swift build", "Build it"), Step::new("swift test", test)];
        Project::of_kind("Swift package", steps)
    } else if here.names.iter().any(|n| n.ends_with(".xcodeproj") || n.ends_with(".xcworkspace")) {
        Project::of_kind("Xcode project", vec![Step::new("xed .", "Open it in Xcode")])
    } else if here.has("Gemfile") {
        ruby(here)
    } else if here.has("gradlew") {
        Project::of_kind("Gradle project", vec![Step::new("./gradlew build", "Build it")])
    } else if here.has("pom.xml") {
        Project::of_kind("Maven project", vec![Step::new("mvn package", "Build it")])
    } else if here.has("index.html") {
        Project::of_kind("Website", vec![Step::new("open index.html", "See it in your browser")])
    } else {
        Project::default()
    }
}

fn with_optional(kind: &str, first: Option<Step>, then: Step) -> Project {
    Project::of_kind(kind, first.into_iter().chain([then]).collect())
}

fn ruby(here: &Listing<'_>) -> Project {
    let mut steps = vec![Step::new("bundle install", "Install its gems")];
    if !here.folder.join("bin/rails").is_file() {
        return Project::of_kind("Ruby project", steps);
    }
    steps.push(Step::new("bin/rails server", "Start it"));
    Project::of_kind("Rails project", steps)
}

/// What projects of any kind may have: containers, a Makefile, settings, a repository.
pub(super) fn add_common_steps(here: &Listing<'_>, project: &mut Project) {
    if here.has_any(&COMPOSE_FILES) {
        name_if_unknown(project, "Docker Compose project");
        project.steps.push(Step::new("docker compose up -d", "Start its containers"));
    }
    if here.has("Makefile") {
        name_if_unknown(project, "Project with a Makefile");
        if project.steps.is_empty() {
            project.steps.push(Step::new("make", "Build it"));
        }
    }
    if !project.kind.is_empty() && here.has(".env.example") && !here.has(".env") {
        let copy = Step::setup("cp -n .env.example .env", "It needs a .env file for its settings");
        project.steps.insert(0, copy);
    }
    if here.has(".git") {
        name_if_unknown(project, "Git repository");
    }
}

fn name_if_unknown(project: &mut Project, kind: &str) {
    if project.kind.is_empty() {
        kind.clone_into(&mut project.kind);
    }
}
