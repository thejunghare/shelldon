//! JavaScript projects, by what `package.json` says.

use serde::Deserialize;
use serde_json::{Map, Value};

use super::kinds::NOT_INSTALLED;
use super::{Listing, Project, Step};
use crate::complete;

const LOCKFILES: [(&str, &str); 5] = [
    ("pnpm-lock.yaml", "pnpm"),
    ("yarn.lock", "yarn"),
    ("bun.lock", "bun"),
    ("bun.lockb", "bun"),
    ("package-lock.json", "npm"),
];
/// A dependency and the name to show for it. The first match wins, so frameworks come
/// before the libraries they use.
const FRAMEWORKS: [(&str, &str); 14] = [
    ("next", "Next.js"),
    ("nuxt", "Nuxt"),
    ("astro", "Astro"),
    ("@sveltejs/kit", "SvelteKit"),
    ("expo", "Expo"),
    ("react-native", "React Native"),
    ("@angular/core", "Angular"),
    ("electron", "Electron"),
    ("@nestjs/core", "NestJS"),
    ("vue", "Vue"),
    ("svelte", "Svelte"),
    ("react", "React"),
    ("express", "Express"),
    ("vite", "Vite"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Package {
    dependencies: Option<Map<String, Value>>,
    dev_dependencies: Option<Map<String, Value>>,
    description: Option<Value>,
}

impl Package {
    fn needs(&self, name: &str) -> bool {
        self.dependency_lists().any(|list| list.contains_key(name))
    }

    fn needs_something(&self) -> bool {
        self.dependency_lists().any(|list| !list.is_empty())
    }

    fn dependency_lists(&self) -> impl Iterator<Item = &Map<String, Value>> {
        [&self.dependencies, &self.dev_dependencies].into_iter().flatten()
    }
}

/// The project, or `None` when `package.json` is damaged.
pub(super) fn read(here: &Listing<'_>) -> Option<Project> {
    let package: Package = serde_json::from_str(&here.read("package.json")).ok()?;
    let manager = LOCKFILES.iter().find(|(lock, _)| here.has(lock)).map_or("npm", |(_, pm)| pm);
    let framework = FRAMEWORKS.iter().find(|(dependency, _)| package.needs(dependency));
    let framework = framework.map_or("Node", |(_, name)| name);
    let scripts = complete::scripts(here.folder);
    let has_script = |name: &&str| scripts.iter().any(|script| script == name);

    let mut steps = Vec::new();
    if package.needs_something() && !here.has("node_modules") {
        steps.push(Step::setup(format!("{manager} install"), NOT_INSTALLED));
    }
    if let Some(run) = ["dev", "start", "serve"].iter().find(|name| has_script(name)) {
        steps.push(Step::new(format!("{manager} run {run}"), "Start it"));
    }
    if has_script(&"test") {
        steps.push(Step::new(format!("{manager} test"), "Run the tests"));
    }
    Some(Project {
        kind: format!("{framework} project ({manager})"),
        about: package.description.as_ref().and_then(Value::as_str).unwrap_or_default().to_owned(),
        scripts,
        steps,
    })
}
