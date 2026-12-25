"""Ghost suggestions: complete() is instant and local, suggest() asks the SI.

A wrong suggestion is worse than none, so the SI's answer is checked against what was
typed and what exists on this Mac, and dropped when it doesn't hold up.
"""
import asyncio
import os
import re
import time

from . import complete as local
from . import context, generate, habits, llm, prompts, store

# Bump when the prompt or the checks change, so older suggestions aren't reused.
VERSION = "v2"
_cache = store.DiskCache("suggest", max_items=2000)
_cache.keep(lambda key: key.startswith(VERSION + "\0"))
_nothing: dict[str, float] = {}          # lines the SI had no good answer for -> when to ask again
RETRY_AFTER = 600.0
_inflight: asyncio.Task | None = None
MAX_SUFFIX = 160

_PLACEHOLDER = re.compile(
    r"<[\w .-]+>|\[[\w .-]+\]|\.\.\.|…|path/to|\byour[-_ ]?\w+|\bexample\.(com|org)|\bJohn Doe\b|"
    r"\b(file|dir|folder|branch|repo|user|package|container)[-_]?name\b", re.IGNORECASE)
_READS_A_PATH = ("cd", "cat", "less", "head", "tail", "source", "code", "bat")


def _open_quote(typed: str) -> bool:
    """Whether the cursor is inside quotes: the user's own words, not ours to guess."""
    quote = ""
    chars = iter(typed)
    for c in chars:
        if c == "\\" and quote != "'":
            next(chars, None)
        elif quote:
            quote = "" if c == quote else quote
        elif c in "\"'":
            quote = c
    return bool(quote)


def _clean(typed: str, answer: str) -> str:
    """The text to add after `typed`, from an answer that should be the whole line."""
    lines = [l.strip() for l in answer.strip().splitlines() if l.strip(" `")]
    line = lines[0].strip("`") if lines else ""
    line = re.sub(r"^(?:[$%]|=>|output:|complete:)\s+", "", line, flags=re.IGNORECASE)
    start = typed.lstrip()
    if line.startswith(start):
        suffix = line[len(start):]
    elif line.startswith(start.rstrip()):
        suffix = line[len(start.rstrip()):].lstrip()
    else:
        return ""                        # a different command, or prose
    suffix = suffix.rstrip()
    return suffix if len(suffix) <= MAX_SUFFIX else ""


def _holds_up(typed: str, suffix: str, cwd: str) -> bool:
    """Whether a completed line is safe and believable enough to show."""
    line = typed + suffix
    if not suffix.strip() or _PLACEHOLDER.search(suffix) or _open_quote(line):
        return False
    if generate._local_risk(line):
        return False                     # never put a risky command one keypress away
    before = typed.split()
    joined = not typed[-1].isspace() and not suffix[0].isspace()   # continues the last word
    if not joined and not typed[-1].isspace():
        return False                     # no space typed yet: as likely finished as not
    if joined and (re.fullmatch(r"-\w+", before[-1]) or "://" in before[-1]):
        return False                     # "ls -la" is complete, not the start of "-laa"
    if len(before) > 1 and before[1] in ("rm", "remove", "uninstall", "delete"):
        return False                     # what to delete is the user's choice
    words = line.split()
    new = words[len(before) - (1 if joined else 0):]
    if any(w in before and len(w) > 1 for w in new):
        return False                     # repeats what's already there

    if words[0] == "git" and len(words) > 1 and not words[1].startswith("-"):
        if words[1] in new and words[1] not in local.SUBCOMMANDS["git"]:
            return False
        if words[-1] in new and words[1:-1] in (["switch", "-c"], ["checkout", "-b"], ["branch"]):
            return words[-1].startswith("-") or words[-1] not in local.branches(cwd)
        if words[1] in local._BRANCH_COMMANDS and len(words) == 3 and words[2] in new:
            return words[2] in local.branches(cwd) \
                and words[2] != local.current_branch(cwd)
    if words[0] in _READS_A_PATH:
        for w in new:
            if w in local._SEPARATORS or local._NOT_PLAIN.search(w):
                break
            if not w.startswith("-") and not w.isdigit() \
                    and not os.path.exists(os.path.join(cwd, os.path.expanduser(w))):
                return False
    return True


def habits_here(cwd: str) -> str:
    """Commands this person uses, for models running on this Mac only."""
    usual = [c for c, _ in (habits.favourites(cwd) or habits.favourites(least=5))[:8]]
    return f"\nCommands they often use: {'; '.join(usual)}" if usual else ""


async def complete(typed: str, cwd: str) -> str:
    """An instant suggestion from this Mac alone, or ""."""
    if "\n" in typed or not typed.strip():
        return ""
    return await asyncio.to_thread(local.complete, typed, cwd)


async def suggest(typed: str, cwd: str) -> str:
    """Returns the text to show after the cursor, or "" for no suggestion."""
    global _inflight
    if len(typed.strip()) < 2 or "\n" in typed or _open_quote(typed):
        return ""
    if context.redact(typed) != typed:               # never send lines holding secrets
        return ""
    where = await asyncio.to_thread(context.describe, cwd)
    key = "\0".join((VERSION, where, typed))         # the same words mean other things elsewhere
    hit = _cache.get(key)
    if hit is not None:                              # files and branches may be gone by now
        return hit if await asyncio.to_thread(_holds_up, typed, hit, cwd) else ""
    if _nothing.get(key, 0) > time.monotonic():
        return ""

    if _inflight and not _inflight.done():
        _inflight.cancel()                           # user kept typing; drop the old request
    if llm.is_local():                               # file names only go to a model on this Mac
        where += await asyncio.to_thread(context.surroundings, cwd) + habits_here(cwd)
    _inflight = asyncio.create_task(llm.complete(
        "suggest", prompts.SUGGEST_SYSTEM, prompts.suggest_user(typed, where), max_tokens=100))
    try:
        answer, _ = await _inflight
    except asyncio.CancelledError:
        return ""
    suffix = _clean(typed, answer)
    if suffix and await asyncio.to_thread(_holds_up, typed, suffix, cwd):
        _cache.put(key, suffix)
        return suffix
    if len(_nothing) > 500:
        _nothing.clear()
    _nothing[key] = time.monotonic() + RETRY_AFTER
    return ""
