"""Learns how you use the terminal: what you run, where, and what comes after what.

Kept in one private file on this Mac (~/.cache/ai-terminal/habits.json) and never sent to
a cloud provider. Lines holding secrets, lines starting with a space and commands that
failed are not learned. `ait forget` deletes it; AIT_LEARN=0 stops it.
"""
import json
import os
import re
import shutil
import threading
import time

from . import complete, context, store

MAX_COMMANDS, MAX_FOLDERS = 1500, 300
# Too common to mean anything: never predicted, and looked through when pairing commands.
NOISE = {"clear", "ls", "ll", "la", "pwd", "exit", "history", "cls", "ls -la", "ls -l", "ls -a", "cd"}
_OURS = ("ait", "why")
_BUILTINS = {"cd", "source", "export", "alias", "echo", "pushd", "popd", "."}
_lock = threading.Lock()
_data: dict | None = None


def _path() -> str:
    return os.path.join(store.CACHE_DIR, "habits.json")


def _load() -> dict:
    global _data
    if _data is None:
        try:
            with open(_path(), encoding="utf-8") as f:
                _data = json.load(f)
            _data["commands"], _data["folders"], _data["next"], _data["since"]
        except (OSError, ValueError, KeyError, TypeError):
            _data = {"commands": {}, "folders": {}, "next": {}, "since": int(time.time()), "imported": False}
    return _data


def _save() -> None:
    d = _load()
    if len(d["commands"]) > MAX_COMMANDS:              # keep what's recent or frequent
        ranked = sorted(d["commands"], key=lambda c: (d["commands"][c][0] > 2, d["commands"][c][1]))
        for command in ranked[:len(ranked) - MAX_COMMANDS * 3 // 4]:
            del d["commands"][command]
            d["next"].pop(command, None)
    while len(d["folders"]) > MAX_FOLDERS:
        d["folders"].pop(next(iter(d["folders"])))
    try:
        os.makedirs(store.CACHE_DIR, mode=0o700, exist_ok=True)
        tmp = _path() + ".tmp"
        with os.fdopen(os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as f:
            json.dump(d, f)
        os.replace(tmp, _path())
    except OSError:
        pass                                           # learning is a bonus; never fail over it


def _worth_learning(command: str) -> bool:
    if not command.strip() or command[0] in " #" or len(command) > 300 or not command.isprintable():
        return False
    return command.split()[0] not in _OURS and context.redact(command) == command


def _count(command: str, folder: str, before: str, when: int) -> None:
    d = _load()
    seen = d["commands"].setdefault(command, [0, 0])
    seen[0] += 1
    seen[1] = max(seen[1], when)
    if folder:
        here = d["folders"].pop(folder, {})            # re-added last: the most recently used
        here[command] = here.get(command, 0) + 1
        d["folders"][folder] = here
    if before and before != command and command not in NOISE:
        after = d["next"].setdefault(before, {})
        after[command] = after.get(command, 0) + 1


def learn(command: str, status: str, folder: str, before: str) -> None:
    """Remember one command that was just run."""
    command = command.rstrip()
    if status not in ("0", "130") or not _worth_learning(command):
        return
    if not _worth_learning(before) or before in NOISE:
        before = ""
    with _lock:
        _count(command, folder, before.rstrip(), int(time.time()))
        _save()


def _looks_right(command: str) -> bool:
    """History has no exit codes, so leave out what can't have worked: typos."""
    words = command.split()
    if words[0] == "git" and len(words) > 1 and not words[1].startswith("-"):
        return words[1] in complete.SUBCOMMANDS["git"]
    return words[0] in _BUILTINS or bool(shutil.which(words[0]))


def import_history(path: str) -> None:
    """Start from the shell history you already have, once."""
    with _lock:
        d = _load()
        if d.get("imported"):
            return
        d["imported"] = True
        try:
            with open(path, "rb") as f:
                lines = f.read()[-2_000_000:].decode("utf-8", "replace").splitlines()
        except OSError:
            lines = []
        before, joined = "", False
        for line in lines:
            part, joined = joined, line.endswith("\\")  # skip commands spanning lines
            m = re.match(r": (\d+):\d+;", line)
            command = line[m.end() if m else 0:].rstrip()
            if part or joined or "\ufffd" in command or not _worth_learning(command) \
                    or not _looks_right(command):
                continue
            _count(command, "", before, int(m.group(1)) if m else 0)
            if command not in NOISE:
                before = command
        _save()


def forget() -> str:
    global _data
    with _lock:
        _data = None
        try:
            os.unlink(_path())
        except FileNotFoundError:
            pass
        _load()["imported"] = True                     # forgotten means forgotten: no re-import
        _save()
    return "Forgotten. Shelldon starts learning again from now; AIT_LEARN=0 stops it."


def after(command: str, folder: str = "") -> list[tuple[str, int]]:
    """What usually follows `command`, likeliest first; what you do in `folder` counts more."""
    with _lock:
        d = _load()
        here = d["folders"].get(folder, {})
        found = [(c, n) for c, n in d["next"].get(command, {}).items() if n > 1 and c not in NOISE]
        return sorted(found, key=lambda x: -(x[1] + 2 * min(here.get(x[0], 0), x[1])))


def favourites(folder: str = "", least: int = 2) -> list[tuple[str, int]]:
    """Your most used commands, in one folder or overall."""
    with _lock:
        d = _load()
        counts = d["folders"].get(folder, {}).items() if folder else \
            ((c, v[0]) for c, v in d["commands"].items())
        return sorted(((c, n) for c, n in counts if n >= least and c not in NOISE), key=lambda x: -x[1])


def recent(limit: int = 200) -> list[tuple[str, int]]:
    """(command, times used), newest first."""
    with _lock:
        found = [(c, v) for c, v in _load()["commands"].items() if c not in NOISE]
    return [(c, v[0]) for c, v in sorted(found[::-1], key=lambda x: -x[1][1])[:limit]]


def summary() -> dict:
    """Numbers for `ait me`."""
    with _lock:
        d = _load()
        tools: dict[str, int] = {}
        for command, (n, _) in d["commands"].items():
            tool = command.split()[0]
            tools[tool] = tools.get(tool, 0) + n
        pairs = [(a, b, n) for a, following in d["next"].items() for b, n in following.items()
                 if n > 2 and a.split()[0] not in NOISE]
        folders = [(f, sum(c.values())) for f, c in d["folders"].items()]
    return {"total": sum(tools.values()), "different": len(d["commands"]),
            "tools": sorted(tools.items(), key=lambda x: -x[1]),
            "pairs": sorted(pairs, key=lambda x: -x[2]),
            "folders": sorted(folders, key=lambda x: -x[1])}
