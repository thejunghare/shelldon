"""Suggestions worked out on this Mac, without a model: git branches and changed files,
folders, package.json scripts, Makefile targets, subcommands.

These are instant and only ever offer things that exist, so they are tried before the
SI. Everything here only reads, and nothing is sent anywhere.
"""
import glob
import json
import os
import re
import subprocess

MAX_ENTRIES = 2000        # don't sort through huge folders on every keystroke

# Most used first: "git s" should offer status, not send-email.
SUBCOMMANDS = {
    "git": "status add commit push pull checkout switch branch log diff merge clone fetch stash "
           "rebase restore reset remote init config show tag cherry-pick revert rm mv blame "
           "worktree bisect clean reflog describe grep",
    "npm": "install run start test init update uninstall publish outdated audit exec list",
    "pnpm": "install run add dev build start test update remove exec",
    "yarn": "install add dev build start test remove upgrade run",
    "bun": "install run add dev build test remove init",
    "docker": "ps run build compose images exec logs pull push stop start restart inspect "
              "network volume login info version",
    "docker compose": "up down ps logs build exec run restart stop start pull config",
    "brew": "install update upgrade list search info uninstall services cleanup doctor outdated tap",
    "brew services": "list start stop restart",
    "pip": "install list freeze show uninstall",
    "pip3": "install list freeze show uninstall",
    "uv": "run add sync init venv pip remove lock tool python",
    "cargo": "run build test check add new clippy fmt update init install",
    "go": "run build test mod get install fmt vet version",
    "ollama": "run list pull ps serve show stop rm create",
    "gh": "pr issue repo auth run browse release workflow",
    "gh pr": "create view list checkout status merge diff",
    "ait": "status models suggest use doctor update explain why restart start stop key log",
    "ait suggest": "on history off",
}
SUBCOMMANDS = {k: v.split() for k, v in SUBCOMMANDS.items()}

_ANY_FILE = ("cat", "less", "head", "tail", "open", "code", "vim", "vi", "nvim", "nano", "ls",
             "bat", "wc", "file", "stat", "du", "cp", "mv", "tree")
_BY_EXTENSION = {"python": (".py",), "python3": (".py",), "node": (".js", ".mjs", ".cjs", ".ts"),
                 "bash": (".sh",), "sh": (".sh",), "zsh": (".sh", ".zsh"), "ruby": (".rb",),
                 "source": None, "unzip": (".zip",)}
_BRANCH_COMMANDS = ("switch", "checkout", "merge", "rebase")
_SEPARATORS = ("&&", "||", "|", ";")
# Quotes, variables, globs, escapes...: anything where a word isn't simply its text.
_NOT_PLAIN = re.compile(r"""["'`$*?\[\]{}()<>\\#!&]""")
_NEEDS_ESCAPE = re.compile(r"""([\s"'`$*?\[\]{}()<>\\#!&;|])""")


_PLAIN = re.compile(r"[\w@%+=:,./-]+")


def plain(name: str) -> bool:
    """Whether a name found on disk can go on a command line as it is. Branches and
    scripts come from whoever wrote the project, and may hold ; or $(...)."""
    return bool(_PLAIN.fullmatch(name)) and not name.startswith("-")


def split(typed: str) -> tuple[list[str], str] | None:
    """(finished words, word being typed) of the last command on the line, or None if the
    line uses quoting or other syntax this module doesn't follow."""
    words = re.split(r"\s+", typed.lstrip())
    current = words.pop()
    for i in range(len(words) - 1, -1, -1):
        if words[i] in _SEPARATORS:
            words = words[i + 1:]
            break
    if any(_NOT_PLAIN.search(w) for w in (*words, current)):
        return None
    return words, current


def git(cwd: str, *args: str) -> list[str]:
    """Output lines of a read-only git command; [] on any failure."""
    try:
        out = subprocess.run(["git", "--no-optional-locks", "-C", cwd, *args],
                             capture_output=True, text=True, timeout=0.5)
    except (OSError, subprocess.TimeoutExpired, UnicodeDecodeError):
        return []
    return out.stdout.splitlines() if out.returncode == 0 else []


def branches(cwd: str) -> list[str]:
    """Local branches, most recently used first."""
    found = git(cwd, "for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/heads")
    return [b for b in found if plain(b)]


def current_branch(cwd: str) -> str:
    """The branch you're on, or "" outside a repository or on no branch."""
    return next((b for b in git(cwd, "branch", "--show-current") if plain(b)), "")


def _here(cwd: str) -> list[str]:
    return [b for b in (current_branch(cwd),) if b]


def changes(cwd: str) -> list[tuple[str, str]]:
    """(two-letter status, path relative to cwd) for every changed file."""
    try:
        out = subprocess.run(["git", "--no-optional-locks", "-C", cwd, "status", "--porcelain", "-z"],
                             capture_output=True, text=True, timeout=0.5)
    except (OSError, subprocess.TimeoutExpired, UnicodeDecodeError):
        return []
    top = git(cwd, "rev-parse", "--show-toplevel")
    if out.returncode != 0 or not top:
        return []
    found, fields = [], iter(out.stdout.split("\0"))
    for field in fields:
        if len(field) < 4:
            continue
        status, path = field[:2], field[3:]
        if "R" in status or "C" in status:
            next(fields, None)                       # the old name follows
        found.append((status, os.path.relpath(os.path.join(top[0], path), os.path.realpath(cwd))
                      + ("/" if path.endswith("/") else "")))
    return found


def _first(options: list[str], current: str) -> str:
    """What to add to `current` to reach the first option that continues it."""
    return next((o[len(current):] for o in options if o.startswith(current) and o != current), "")


def _only(options: list[str], current: str) -> str:
    """Like _first, but with nothing typed yet, offer something only if there's no choice."""
    return _first(options, current) if current or len(options) == 1 else ""


def paths(cwd: str, current: str, dirs_only: bool = False, extensions: tuple | None = None) -> str:
    """The rest of a file or folder name, newest match first; folders end in /."""
    folder, _, start = current.rpartition("/")
    base = os.path.join(cwd, os.path.expanduser(folder + "/" if "/" in current else ""))
    found = []
    try:
        with os.scandir(base) as entries:
            for n, e in enumerate(entries):
                if n >= MAX_ENTRIES:
                    return ""
                if not e.name.startswith(start) or (e.name.startswith(".") and not start):
                    continue
                if not e.name.isprintable():
                    continue                         # never draw control characters
                is_dir = e.is_dir()
                if not is_dir and (dirs_only or (extensions and not e.name.endswith(extensions))):
                    continue
                if is_dir and extensions and not start:
                    continue                         # "python " wants the script, not a folder
                found.append((e.stat(follow_symlinks=False).st_mtime, e.name + ("/" if is_dir else "")))
    except OSError:
        return ""
    if any(name.rstrip("/") == start for _, name in found):
        return ""                                    # already a complete name
    names = [name for _, name in sorted(found, reverse=True)]
    return _NEEDS_ESCAPE.sub(r"\\\1", _only(names, start))


def scripts(cwd: str) -> list[str]:
    try:
        with open(os.path.join(cwd, "package.json"), encoding="utf-8") as f:
            names = [s for s in json.load(f).get("scripts", {}) if plain(s)]
        usual = [s for s in ("dev", "start", "build", "test") if s in names]
        return list(dict.fromkeys([*usual, *names]))
    except (OSError, ValueError, AttributeError, TypeError):
        return []


def _make_targets(cwd: str) -> list[str]:
    for name in ("GNUmakefile", "makefile", "Makefile"):
        try:
            with open(os.path.join(cwd, name), encoding="utf-8") as f:
                return re.findall(r"^([A-Za-z][\w.-]*)\s*:(?!=)", f.read(200_000), re.MULTILINE)
        except (OSError, ValueError):
            continue
    return []


def _ssh_hosts() -> list[str]:
    try:
        with open(os.path.expanduser("~/.ssh/config"), encoding="utf-8") as f:
            hosts = re.findall(r"^\s*Host\s+(.+)$", f.read(), re.MULTILINE | re.IGNORECASE)
    except (OSError, ValueError):
        return []
    return [h for line in hosts for h in line.split() if plain(h)]


def _ollama_models() -> list[str]:
    root = os.path.join(os.environ.get("OLLAMA_MODELS") or os.path.expanduser("~/.ollama/models"),
                        "manifests/registry.ollama.ai/library")
    files = sorted(glob.glob(os.path.join(root, "*", "*")), key=os.path.getmtime, reverse=True)
    return [f"{os.path.basename(os.path.dirname(f))}:{os.path.basename(f)}" for f in files]


def _next_git_step(cwd: str) -> str:
    """After "git ": the step the repository is waiting for."""
    status = [s for s, _ in changes(cwd)]
    if any("U" in s or s in ("AA", "DD") for s in status):
        return "status"                              # conflicts: look before doing anything
    if any(s[0] not in " ?" for s in status):
        return 'commit -m "'
    if status:
        return "add ."
    ahead = git(cwd, "rev-list", "--count", "@{upstream}..HEAD")
    return "push" if ahead and ahead[0] != "0" else "status"


def _git(cwd: str, args: list[str], current: str) -> str:
    if not args:
        return _first(SUBCOMMANDS["git"], current) if current else _next_git_step(cwd)
    sub, rest = args[0], args[1:]
    plain = [a for a in rest if not a.startswith("-")]
    if current.startswith("-"):
        return ""
    if sub == "commit" and not rest and not current:
        return '-m "'
    if sub in _BRANCH_COMMANDS and not rest:
        here = _here(cwd)
        return _only([b for b in branches(cwd) if b not in here], current)
    if sub == "branch" and rest in (["-d"], ["-D"]):
        here = _here(cwd)
        return _first([b for b in branches(cwd) if b not in here], current) if current else ""
    if sub in ("push", "pull") and len(plain) == 0:
        return _only(git(cwd, "remote"), current)
    if sub in ("push", "pull") and len(plain) == 1:
        return _first(_here(cwd), current)
    if sub in ("add", "diff", "restore"):
        if sub == "add":
            files = [p for s, p in changes(cwd) if s[1] != " "]
        elif "--staged" in rest or "--cached" in rest:
            files = [p for s, p in changes(cwd) if s[0] not in " ?"]
        else:
            files = [p for s, p in changes(cwd) if s[1] in "MD"]
            if sub == "restore" and not current:
                return ""                            # throws changes away: the user picks
        files = [f for f in files if f not in rest and f.isprintable()]
        if sub == "add" and not current and not rest and len(files) > 1:
            return "."
        return _NEEDS_ESCAPE.sub(r"\\\1", _only(files, current))
    return ""


def _read_ahead(cwd: str, folder: str) -> str:
    """After "cd some-project": what you'd do first in there."""
    from . import project                            # it uses this module too
    there = os.path.join(cwd, os.path.expanduser(folder))
    if not folder.strip("./") or not os.path.isdir(there):
        return ""
    steps = project.read(there).steps
    return f" && {steps[0][0]}" if steps else ""


def complete(typed: str, cwd: str) -> str:
    """Text to show after the cursor, or "" when nothing local fits."""
    parts = split(typed)
    if not parts or not parts[0]:
        return ""                                    # still typing the command's name
    (command, *args), current = parts

    if command == "git":
        return _git(cwd, args, current)
    if command in ("npm", "pnpm", "yarn", "bun") and args == ["run"]:
        return _first(scripts(cwd), current)
    if command == "make" and not args:
        return _only(_make_targets(cwd), current)
    if command == "ssh" and not args:
        return _only(_ssh_hosts(), current)
    if command == "ollama" and args in (["run"], ["show"], ["stop"]):
        return _first(_ollama_models(), current)
    if command in ("pip", "pip3") and args == ["install", "-r"]:
        return paths(cwd, current, extensions=(".txt",))

    family = " ".join([command, *args])
    if family in SUBCOMMANDS:
        return _first(SUBCOMMANDS[family], current) if current else ""
    if current.startswith("-"):
        return ""
    if command in ("cd", "pushd", "rmdir") and not args:
        return paths(cwd, current, dirs_only=True) or (_read_ahead(cwd, current) if command == "cd" else "")
    if command == "source" and not args and not current:
        return next((v + "/bin/activate" for v in (".venv", "venv")
                     if os.path.isfile(os.path.join(cwd, v, "bin/activate"))), "")
    if command in _BY_EXTENSION and not args:
        return paths(cwd, current, extensions=_BY_EXTENSION[command])
    if command in _ANY_FILE:
        return paths(cwd, current)
    return ""
