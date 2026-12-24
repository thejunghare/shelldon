"""Guesses the next command from the last one, the project and your own habits, to show
on an empty prompt. Worked out on this Mac; nothing is sent anywhere."""
import os
import re
import shlex

from . import complete, context, generate, project

FIELD_SEP = "\x1f"
# Exit codes that say nothing went wrong enough to ask `why`: "no match" from grep or
# test, and commands the user stopped.
_NOT_FAILURES = ("1", "130", "141", "143", "146", "148")
_INSTALL = re.compile(r"(?:npm|pnpm|yarn|bun) (?:install|i|ci)|yarn|uv sync|bundle install|flutter pub get|"
                      r"pip3? install -r \S+")
_ENTERS = ("cd", "pushd", "popd", "z")


def _after_git(sub: str, cwd: str) -> str:
    if sub == "init":
        return "git add ." if complete.changes(cwd) else ""
    if sub == "add":
        return 'git commit -m "' if any(s[0] not in " ?" for s, _ in complete.changes(cwd)) else ""
    if sub == "commit":
        branch, remotes = complete.current_branch(cwd), complete.git(cwd, "remote")
        if not branch or not remotes:
            return ""
        if complete.git(cwd, "rev-parse", "--abbrev-ref", "@{upstream}"):
            return "git push"
        remote = "origin" if "origin" in remotes else remotes[0]
        return f"git push -u {remote} {branch}" if complete.plain(remote) else ""
    return ""


def _new_folder(words: list[str], cwd: str) -> str:
    """The folder `git clone` or `mkdir` just made."""
    args = [w for w in words if not w.startswith("-")]
    if args[:2] == ["git", "clone"] and len(args) in (3, 4):
        name = args[3] if len(args) == 4 else re.sub(r"(\.git)?/*$", "", args[2]).rpartition("/")[2]
    elif args[0] == "mkdir" and len(args) == 2:
        name = args[1]
    else:
        return ""
    return name if name and os.path.isdir(os.path.join(cwd, os.path.expanduser(name))) else ""


def _ok(command: str, cwd: str) -> bool:
    """Whether a command from history is fine to offer unasked."""
    if generate._local_risk(command) or context.redact(command) != command or not command.isprintable():
        return False
    m = re.fullmatch(r"cd ([\w./~-]+)", command)
    return not m or os.path.isdir(os.path.join(cwd, os.path.expanduser(m.group(1))))


def predict(cwd: str, last: str, status: str, venv: str = "", habits: tuple | list = (),
            entered: bool = False) -> str:
    """The likely next command, or "". `habits` are commands that usually followed `last`."""
    try:
        words = shlex.split(last)
    except ValueError:
        words = last.split()
    if words and status != "0":
        branch = complete.current_branch(cwd) if words == ["git", "push"] else ""
        if branch and not complete.git(cwd, "rev-parse", "--abbrev-ref", "@{upstream}") \
                and "origin" in complete.git(cwd, "remote"):
            return f"git push -u origin {branch}"
        return "" if status in _NOT_FAILURES else "why"

    if words:
        if folder := _new_folder(words, cwd):
            return f"cd {shlex.quote(folder) if not folder.startswith('~') else folder}"
        if words[0] == "git" and len(words) > 1 and (step := _after_git(words[1], cwd)):
            return step
    steps = [c for c, _ in project.read(cwd, venv).steps]
    setting_up = bool(_INSTALL.fullmatch(last.strip())) or words[:1] == ["source"] \
        or "venv" in words or words[:3] == ["cp", "-n", ".env.example"]
    if setting_up:
        steps = [s for s in steps if s != last.strip()]
        return steps[0] if steps else ""
    for command in habits:
        if command != last and _ok(command, cwd):
            return command
    if steps and (entered or not words or words[0] in _ENTERS):
        return steps[0]
    return ""


def reply(payload: str, cwd: str) -> str:
    """"<next command>\\x1f<line about the project>" for the shell. The payload is
    status, last command, active venv, "1" on entering a folder, then habits."""
    status, last, venv, entered, *habits = payload.split(FIELD_SEP) + [""] * 4
    step = predict(cwd, last, status, venv, [h for h in habits if h], entered == "1")
    about = project.hint(cwd, project.read(cwd, venv)) if entered == "1" else ""
    return f"{step}{FIELD_SEP}{about}"
