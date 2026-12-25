import asyncio
import re

from . import context, llm, project, prompts

_COMMAND = re.compile(r"^\s*COMMAND\s*:\s*(.+)$", re.IGNORECASE | re.MULTILINE)
_RISK = re.compile(r"^\s*RISK\s*:\s*(.+)$", re.IGNORECASE | re.MULTILINE)

# Where a command name can start: line start, after ; & | ( { ` $( or a keyword such as
# `do`, inside sh -c '...', or after a wrapper such as sudo or xargs (whose options may
# take values). Then any FOO=1 assignments, a path (/bin/rm) and \ (\rm skips aliases).
_START = (r"(?:^|[;&|({`!\n]|\$\(|\s-c\s*['\"]|\bxargs\b(?:[^;&|]*?\s)?|"
          r"\b(?:do|then|else|sudo|doas|env|command|exec|nohup|time)(?:\s+-\S+)*)"
          r"\s*(?:\w+=\S*\s+)*\\?(?:[\w.~-]*/)*")
_RUNNERS = r"(?:sudo\s+)?(?:ba|z|da|k|fi)?sh|python\d*(?:\.\d+)?|perl|ruby|node|osascript"
_GIT = r"\bgit\s+(?:-[Cc]\s+\S+\s+|-\S+\s+)*"       # git, with options before the subcommand

# Checked locally too, so a model that says "none" can't hide these. Anything that
# matches asks y/n before running, so false alarms are cheap and misses are not.
_DANGER = [
    (re.compile(r"\b(sudo|doas)\b"), "Runs with administrator rights."),
    (re.compile(_START + r"(rm|rmdir|unlink|shred|srm)\b(?!-)|\s-delete\b|" + _GIT + r"rm\b"),
     "Deletes files. They skip the Trash."),
    (re.compile(r"\brsync\b.*\s--(delete|remove-source)"), "Deletes files. They skip the Trash."),
    (re.compile(r"\b(dd|mkfs|newfs\w*|diskutil\s+(erase\w*|partition\w*|zero\w*))\b"), "Can erase a disk."),
    (re.compile(r"\bch(mod|own|flags)\s+(-\w*R|--recursive)"), "Changes permissions recursively."),
    (re.compile(r"\b(curl|wget)\b.*\|\s*(" + _RUNNERS + r")\b|<\(\s*(curl|wget)\b"),
     "Downloads and runs a script."),
    (re.compile(r"\beval\b"), "Runs code that is only known when it runs."),
    (re.compile(r"\b(kill|killall|pkill)\b"), "Stops running processes."),
    (re.compile(_START + r"(shutdown|reboot|halt)\b"), "Shuts down or restarts your Mac."),
    (re.compile(_GIT + r"(reset\s+(.*\s)?--hard|clean\s+(.*\s)?(-\w*f|--force)|"
                r"push\b.*\s(--force\S*|-\w*f|--delete|-d|--mirror|:\S+|\+\S+)|"
                r"(checkout|switch)\s+(.*\s)?(-f\b|--force|--discard-changes)|"
                r"checkout\s+(.*\s)?(--\s|\.)|restore\b|branch\s+(.*\s)?-D|stash\s+(drop|clear))"),
     "Throws away git changes for good."),
    (re.compile(r"\b(docker|podman)\b.*\s(rm|rmi|prune)\b|\bdocker[ -]compose\b.*\sdown\b.*\s(-v|--volumes)\b"),
     "Deletes containers, images or volumes."),
    (re.compile(r"\bbrew\s+(uninstall|remove|rm)\b"), "Uninstalls software."),
    (re.compile(r"\bcrontab\s+-r\b|\bdefaults\s+delete\b"), "Deletes settings for good."),
    (re.compile(r"\b(sed|perl)\s+(.*\s)?-\w*i"), "Edits files in place."),
    (re.compile(r"(^|[^>])>\|?\s*(?!/dev/null\b)[^>&\s]|\btee\s+(?!-a)|\btruncate\b"), "Overwrites a file."),
    (re.compile(_START + r"(mv|cp)\b(?![^;&|]*\s-\w*[in])|" + _START + r"ln\s+(.*\s)?-\w*f"),
     "Can overwrite existing files."),
]


def _local_risk(command: str) -> str:
    for pattern, message in _DANGER:
        if pattern.search(command):
            return message
    return ""


_NO_RISK = re.compile(r"(none\b.*|no|n/?a|no risks?|nothing)?\.?", re.IGNORECASE)
_ASK_FIRST = re.compile(r"(^|&&\s*|;\s*)(cp|mv)(?=\s)(?![^;&|]*\s-\w*[in])")


def _tidy(command: str, cwd: str) -> str:
    """Fixes that need no model: no prompt sign, short paths, and no silent overwriting."""
    command = command.strip().strip("`").strip().removeprefix("$ ")
    if cwd.count("/") > 1:
        command = re.sub(r"(?<![\w/.~-])" + re.escape(cwd.rstrip("/") + "/"), "", command)
    return _ASK_FIRST.sub(r"\1\2 -i", command)


async def generate(request: str, cwd: str) -> str:
    """Returns "<command>\\n<risk or empty>" for the shell to place on the prompt."""
    request = request.strip().lstrip("#").strip()
    if not request:
        return "ERR: Type what you want after #, e.g.  # make a new folder here"
    where = await asyncio.to_thread(context.describe, cwd)
    steps = (await asyncio.to_thread(project.read, cwd)).steps
    if steps:
        where += "\nUsual commands here: " + "; ".join(f"{c} ({why.lower()})" for c, why in steps[:4])
    if llm.is_local():                               # file names only go to a model on this Mac
        where += await asyncio.to_thread(context.surroundings, cwd)
    answer, _ = await llm.complete(
        "generate", prompts.GENERATE_SYSTEM,
        prompts.generate_user(context.redact(request), where),
        max_tokens=300)
    m = _COMMAND.search(answer)
    command = (m.group(1) if m else answer.strip().splitlines()[0] if answer.strip() else "")
    command = _tidy(command, cwd)
    if not command:
        return "ERR: The SI didn't return a command. Try rephrasing."
    r = _RISK.search(answer)
    risk = r.group(1).strip() if r else ""
    if _NO_RISK.fullmatch(risk):
        risk = ""
    risk = risk or _local_risk(command)
    return f"{command}\n{risk}"
