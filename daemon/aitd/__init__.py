"""Hands calls to the old Python daemon over to the Rust program.

Shelldon was written in Python up to 0.3. Terminals opened before the update, and the
updater itself, still run `python -m aitd...`; this keeps them working. Remove it in 0.5.
"""
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PROGRAM = os.environ.get("AIT_BIN") or os.path.join(ROOT, "target", "release", "ait")


def _translate(module: str, args: list[str]) -> list[str]:
    if module == "aitd.menu":
        return ["menu", *args]
    if module == "aitd.client":
        return ["refresh"] if args == ["--refresh"] else ["request", *args]
    return ["daemon"]


if "-m" in sys.orig_argv:
    at = sys.orig_argv.index("-m") + 1
    os.execv(PROGRAM, ["ait", *_translate(sys.orig_argv[at], sys.orig_argv[at + 1:])])
