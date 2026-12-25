//! Shows a project: one line on entering it, or a page for `ait here`.

use std::path::Path;

use super::{Project, Step, clean_name, read};
use crate::shell::git;
use crate::text::{Frame, Theme, cut, spread, width, wrap};

const MAX_SCRIPTS: usize = 8;
const MAX_STEPS: usize = 4;

/// One line for when you enter a project; `None` anywhere else.
pub fn hint(cwd: &Path, project: &Project) -> Option<String> {
    if project.kind.is_empty() {
        return None;
    }
    let state = git_state(cwd).map(|state| format!(" · {state}")).unwrap_or_default();
    Some(format!("{}{state}", project.kind))
}

/// "on main, 3 changed, 1 to push"; `None` outside a repository.
fn git_state(cwd: &Path) -> Option<String> {
    let mut parts = vec![format!("on {}", git::current_branch(cwd)?)];
    let changed = git::changes(cwd).len();
    let (behind, ahead) = git::behind_and_ahead(cwd).unwrap_or_default();
    for (count, what) in
        [(changed, "changed"), (behind as usize, "to pull"), (ahead as usize, "to push")]
    {
        if count > 0 {
            parts.push(format!("{count} {what}"));
        }
    }
    Some(parts.join(", "))
}

/// The `ait here` answer.
pub fn page(cwd: &Path, home: &Path, venv: Option<&Path>, theme: Theme, columns: usize) -> String {
    let name = cwd.file_name().map_or_else(|| "/".to_owned(), |name| name.to_string_lossy().into());
    let name = cut(&clean_name(&name), 40);
    let frame = Frame::new(theme, columns, &name).at_least(50);
    let project = read(cwd, home, venv);
    if project.kind.is_empty() {
        return frame.block(&["This folder isn't a project Shelldon knows.".to_owned()]);
    }

    let room = frame.room();
    let mut body = vec![theme.accent(&project.kind)];
    if let Some(state) = git_state(cwd) {
        body.push(theme.dim(&cut(&state, room)));
    }
    if !project.about.is_empty() {
        body.push(String::new());
        body.extend(wrap(&project.about, room));
    }
    if !project.scripts.is_empty() {
        body.extend([String::new(), theme.dim("SCRIPTS")]);
        body.extend(wrap(&script_list(&project.scripts), room));
    }
    let mut steps: Vec<Step> = project.steps.into_iter().take(MAX_STEPS).collect();
    if !git::changes(cwd).is_empty() {
        steps.push(Step::new("git status", "See what you've changed"));
    }
    if !steps.is_empty() {
        body.extend([String::new(), theme.dim("YOU COULD")]);
        body.extend(steps.iter().map(|step| step_line(step, theme, room)));
    }
    frame.footer("tab on an empty prompt to choose").block(&body)
}

fn script_list(scripts: &[String]) -> String {
    let shown = scripts.iter().take(MAX_SCRIPTS).map(String::as_str).collect::<Vec<_>>();
    let more = scripts.len().saturating_sub(MAX_SCRIPTS);
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    format!("{}{more}", shown.join("  "))
}

fn step_line(step: &Step, theme: Theme, room: usize) -> String {
    let why = cut(step.why, room / 2);
    let command = cut(&step.command, room - width(&why) - 2);
    spread(&theme.bold(&command), &theme.dim(&why), room)
}
