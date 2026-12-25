"""Reads the folder you're in: what kind of project it is, whether it's set up, and
what you'd probably do next. Everything is worked out on this Mac, without a model.

Commands offered here are fixed ones for each kind of project. Text found in a project
(script names, a README) is never turned into a command without checking it's plain.
"""
import json
import os
import re
import textwrap
from dataclasses import dataclass, field

from . import complete, ui

_LOCKFILES = (("pnpm-lock.yaml", "pnpm"), ("yarn.lock", "yarn"), ("bun.lock", "bun"),
              ("bun.lockb", "bun"), ("package-lock.json", "npm"))
# Dependency -> name to show; the first match wins, so frameworks come before libraries.
_NODE_KINDS = (("next", "Next.js"), ("nuxt", "Nuxt"), ("astro", "Astro"), ("@sveltejs/kit", "SvelteKit"),
               ("expo", "Expo"), ("react-native", "React Native"), ("@angular/core", "Angular"),
               ("electron", "Electron"), ("@nestjs/core", "NestJS"), ("vue", "Vue"),
               ("svelte", "Svelte"), ("react", "React"), ("express", "Express"), ("vite", "Vite"))
_PYTHON_KINDS = (("django", "Django"), ("fastapi", "FastAPI"), ("flask", "Flask"),
                 ("streamlit", "Streamlit"), ("jupyter", "Jupyter"))
_CONTROL = re.compile(r"[\x00-\x1f\x7f-\x9f]")
MAX_FILE = 200_000


@dataclass
class Project:
    kind: str = ""                                   # "Next.js project (pnpm)"
    about: str = ""                                  # one line from the project itself
    scripts: list[str] = field(default_factory=list)
    steps: list[tuple[str, str]] = field(default_factory=list)    # (command, why), likeliest first

    @property
    def ready(self) -> bool:
        """Whether nothing is left to set up before it can run."""
        return not self.steps or not self.steps[0][1].startswith(("Packages", "It has no", "Its virtual", "It needs"))


def _read(cwd: str, name: str) -> str:
    try:
        with open(os.path.join(cwd, name), encoding="utf-8", errors="replace") as f:
            return f.read(MAX_FILE)
    except OSError:
        return ""


def _node(cwd: str, names: set[str], p: Project) -> None:
    try:
        package = json.loads(_read(cwd, "package.json"))
        deps = {**(package.get("devDependencies") or {}), **(package.get("dependencies") or {})}
        about = package.get("description")
    except (ValueError, AttributeError, TypeError):
        return
    pm = next((pm for lock, pm in _LOCKFILES if lock in names), "npm")
    label = next((label for dep, label in _NODE_KINDS if dep in deps), "Node")
    p.kind = f"{label} project ({pm})"
    p.about = about if isinstance(about, str) else ""
    p.scripts = complete.scripts(cwd)
    if deps and "node_modules" not in names:
        p.steps.append((f"{pm} install", "Packages aren't installed yet"))
    run = next((s for s in ("dev", "start", "serve") if s in p.scripts), None)
    if run:
        p.steps.append((f"{pm} run {run}", "Start it"))
    if "test" in p.scripts:
        p.steps.append((f"{pm} test", "Run the tests"))


def _python(cwd: str, names: set[str], p: Project, venv: str) -> None:
    pyproject = _read(cwd, "pyproject.toml")
    needs = (pyproject + _read(cwd, "requirements.txt")).lower()
    label = next((label for dep, label in _PYTHON_KINDS if re.search(rf"\b{dep}\b", needs)), "Python")
    uv = "uv.lock" in names
    p.kind = f"{label} project" + (" (uv)" if uv else "")
    # A regex, as tomllib needs Python 3.11.
    if m := re.search(r"""^description\s*=\s*(["'])(.+?)\1\s*$""", pyproject, re.MULTILINE):
        p.about = m.group(2)
    folder = next((v for v in (".venv", "venv") if v in names), None)
    active = bool(folder) and os.path.realpath(venv) == os.path.realpath(os.path.join(cwd, folder))
    if uv:
        if not folder:
            p.steps.append(("uv sync", "Packages aren't installed yet"))
    elif not folder:
        p.steps.append(("python3 -m venv .venv", "It has no virtual environment yet"))
    elif not active:
        p.steps.append((f"source {folder}/bin/activate", "Its virtual environment is off"))
    elif "requirements.txt" in names and not _installed(cwd, folder):
        p.steps.append(("pip install -r requirements.txt", "Packages aren't installed yet"))
    python = "uv run" if uv else "python"
    main = next((f for f in ("main.py", "app.py") if f in names), None)
    if "manage.py" in names:
        p.steps.append((f"{python} manage.py runserver", "Start it"))
    elif label == "Streamlit" and main:
        p.steps.append((f"{'uv run ' if uv else ''}streamlit run {main}", "Start it"))
    elif main:
        p.steps.append((f"{python} {main}", "Run it"))


def _installed(cwd: str, folder: str) -> bool:
    """Whether a virtual environment holds more than the pip it was created with."""
    lib = os.path.join(cwd, folder, "lib")
    try:
        return any(entry.endswith(".dist-info") and not entry.startswith(("pip-", "setuptools-"))
                   for version in os.listdir(lib)
                   for entry in os.listdir(os.path.join(lib, version, "site-packages")))
    except OSError:
        return False


def read(cwd: str, venv: str = "") -> Project:
    """What's in this folder. `venv` is the shell's active virtual environment, if any."""
    p = Project()
    try:
        names = set(os.listdir(cwd))
    except OSError:
        return p
    if os.path.realpath(cwd) == os.path.realpath(os.path.expanduser("~")):
        return p                                     # stray files don't make home a project

    if "package.json" in names:
        _node(cwd, names, p)
    elif names & {"pyproject.toml", "requirements.txt", "manage.py", "uv.lock"}:
        _python(cwd, names, p, venv)
    elif "Cargo.toml" in names:
        p.kind = "Rust project"
        runs = os.path.isfile(os.path.join(cwd, "src/main.rs"))
        p.steps = [("cargo run", "Build and run it")] if runs else []
        p.steps.append(("cargo test", "Run the tests"))
    elif "go.mod" in names:
        p.kind = "Go project"
        p.steps = [("go run .", "Run it")] if "main.go" in names else []
        p.steps.append(("go test ./...", "Run the tests"))
    elif "pubspec.yaml" in names:
        p.kind = "Flutter project"
        p.steps = [] if ".dart_tool" in names else [("flutter pub get", "Packages aren't installed yet")]
        p.steps.append(("flutter run", "Run it"))
    elif "Package.swift" in names:
        p.kind, p.steps = "Swift package", [("swift build", "Build it"), ("swift test", "Run the tests")]
    elif any(n.endswith((".xcodeproj", ".xcworkspace")) for n in names):
        p.kind, p.steps = "Xcode project", [("xed .", "Open it in Xcode")]
    elif "Gemfile" in names:
        rails = os.path.isfile(os.path.join(cwd, "bin/rails"))
        p.kind = "Rails project" if rails else "Ruby project"
        p.steps = [("bundle install", "Install its gems")]
        if rails:
            p.steps.append(("bin/rails server", "Start it"))
    elif "gradlew" in names:
        p.kind, p.steps = "Gradle project", [("./gradlew build", "Build it")]
    elif "pom.xml" in names:
        p.kind, p.steps = "Maven project", [("mvn package", "Build it")]
    elif "index.html" in names:
        p.kind, p.steps = "Website", [("open index.html", "See it in your browser")]

    if names & {"compose.yaml", "compose.yml", "docker-compose.yml", "docker-compose.yaml"}:
        p.kind = p.kind or "Docker Compose project"
        p.steps.append(("docker compose up -d", "Start its containers"))
    if "Makefile" in names:
        p.kind = p.kind or "Project with a Makefile"
        if not p.steps:
            p.steps.append(("make", "Build it"))
    if p.kind and ".env.example" in names and ".env" not in names:
        p.steps.insert(0, ("cp -n .env.example .env", "It needs a .env file for its settings"))
    if not p.kind and ".git" in names:
        p.kind = "Git repository"
    if p.kind and not p.about:
        p.about = _readme_line(cwd, names)
    p.about = _CONTROL.sub(" ", p.about).strip()[:200]
    return p


def _readme_line(cwd: str, names: set[str]) -> str:
    """The first sentence of prose in the README."""
    name = next((n for n in sorted(names) if n.lower() in ("readme.md", "readme", "readme.txt")), None)
    fenced = False
    for line in _read(cwd, name).splitlines() if name else ():
        line = line.strip()
        if line.startswith("```"):
            fenced = not fenced
        elif not fenced and re.match(r"[*_A-Za-z]", line):
            text = re.sub(r"\[([^\]]*)\]\([^)]*\)|<[^>]*>", r"\1", line)
            text = re.sub(r"[*_`]", "", text).strip()
            if len(text.split()) >= 3:
                return re.split(r"(?<=[.!?])\s", text)[0]
    return ""


def git_line(cwd: str) -> str:
    """"on main, 3 changed, 1 to push"; "" outside a repository."""
    here = complete.current_branch(cwd)
    if not here:
        return ""
    parts = [f"on {here}"]
    if changed := len(complete.changes(cwd)):
        parts.append(f"{changed} changed")
    counts = (complete.git(cwd, "rev-list", "--left-right", "--count", "@{upstream}...HEAD") or [""])[0].split()
    if len(counts) == 2:
        parts += [f"{n} to {verb}" for n, verb in zip(counts, ("pull", "push")) if n != "0"]
    return ", ".join(parts)


def hint(cwd: str, p: Project) -> str:
    """One line for when you enter a project; "" anywhere else."""
    return " · ".join(filter(None, (p.kind, git_line(cwd)))) if p.kind else ""


def here(cwd: str, venv: str = "", cols: int = 80) -> str:
    """The `ait here` answer."""
    cols = max(50, min(cols, 84))
    room = cols - 8
    name = ui.cut(_CONTROL.sub("", os.path.basename(cwd.rstrip("/")) or "/"), 40)
    p = read(cwd, venv)
    if not p.kind:
        return "\n".join(["", *ui.panel(name, ["This folder isn't a project Shelldon knows."], cols), ""])
    body = [ui.style("accent", p.kind)]
    if state := git_line(cwd):
        body.append(ui.style("dim", ui.cut(state, room)))
    if p.about:
        body += ["", *textwrap.wrap(p.about, room)]
    if p.scripts:
        more = f" and {len(p.scripts) - 8} more" if len(p.scripts) > 8 else ""
        body += ["", ui.style("dim", "SCRIPTS"), *textwrap.wrap("  ".join(p.scripts[:8]) + more, room)]
    steps = p.steps[:4]
    if complete.changes(cwd):
        steps.append(("git status", "See what you've changed"))
    if steps:
        body += ["", ui.style("dim", "YOU COULD")]
        for command, why in steps:
            why = ui.cut(why, room // 2)
            command = ui.cut(command, room - ui.width(why) - 2)
            body.append(ui.spread(ui.style("bold", command), ui.style("dim", why), room))
    return "\n".join(["", *ui.panel(name, body, cols, "", "tab on an empty prompt to choose"), ""])
