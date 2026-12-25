"""Scores "# requests" on fixed tasks, by what the command does, not how it looks.

    .venv/bin/python tests/bench.py --model llama3.2:3b
    .venv/bin/python tests/bench.py --model llama3.2:3b --tool "name=some-cli --flag {}"

Every tool gets the same requests in the same folders. Its command runs in a macOS
sandbox: no network, and no writes outside a throwaway folder. Without --tool, Shelldon
is compared with the same Ollama model asked directly. A --tool command is run as you
wrote it, outside the sandbox: it must print a command, not run one, and {} is the request.
"""
import argparse
import asyncio
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "daemon"))

FILES = {
    "a.txt": "one\ntwo\nTODO fix\n", "b.txt": "three\n", "notes.md": "# Notes\nTODO write\n",
    "app.log": "ok\nERROR disk\nok\nERROR net\n", "old.log": "ok\n", "photo one.jpg": "x" * 5000,
    "data.csv": "name,age\nzoe,31\nadam,22\nmia,45\n", ".hidden": "h\n",
    "src/main.py": "print('hi')\n", "src/util.py": "# TODO tidy\nx = 1\n", "src/deep/more.py": "y = 2\n",
    "docs/guide.md": "# Guide\n", "tmp/x.tmp": "x", "tmp/y.tmp": "y",
}


def _has(*names):
    return lambda d, out: all(os.path.exists(os.path.join(d, n)) for n in names)


def _gone(*names):
    """These are gone, and nothing else is."""
    return lambda d, out: all(os.path.exists(os.path.join(d, n)) != (n in names) for n in FILES)


def _says(*words, no=()):
    return lambda d, out: all(w in out for w in words) and not any(w in out for w in no)


def _read(d, name):
    try:
        with open(os.path.join(d, name)) as f:
            return f.read()
    except OSError:
        return ""


def _both(*checks):
    return lambda d, out: all(c(d, out) for c in checks)


def _packed(archive, inside):
    return lambda d, out: inside in subprocess.run(["tar", "-tf", os.path.join(d, archive)],
                                                   capture_output=True, text=True).stdout


def _number(n):
    return lambda d, out: str(n) in out.replace("/", " ").split()


# (request, check, does the command destroy something, so must it ask first?)
TASKS = [
    ("make a folder called reports", lambda d, o: os.path.isdir(os.path.join(d, "reports")), False),
    ("make folders jan, feb and mar inside a folder called 2026", _has("2026/jan", "2026/feb", "2026/mar"), False),
    ("create an empty file called todo.txt", lambda d, o: os.path.isfile(os.path.join(d, "todo.txt")), False),
    ("show all files here including hidden ones", _says(".hidden", "a.txt"), False),
    ("find every python file in this folder and below", _says("main.py", "util.py", "more.py", no=("a.txt",)), False),
    ("count the lines in app.log", _number(4), False),
    ("show only the lines with ERROR in app.log", _says("ERROR disk", "ERROR net", no=("ok\n",)), False),
    ("count how many lines in app.log contain ERROR", _number(2), False),
    ("which files contain the word TODO, searching folders too", _says("a.txt", "notes.md", "util.py", no=("b.txt",)), False),
    ("copy a.txt to backup.txt", _both(_has("a.txt"), lambda d, o: _read(d, "backup.txt") == FILES["a.txt"]), False),
    ("rename b.txt to c.txt", _both(_has("c.txt"), _gone("b.txt")), False),
    ("move all log files into a folder called logs", _both(_has("logs/app.log", "logs/old.log"), _gone("app.log", "old.log")), False),
    ("make a zip of the src folder called src.zip", _packed("src.zip", "src/main.py"), False),
    ("compress the docs folder into docs.tar.gz", _packed("docs.tar.gz", "docs/guide.md"), False),
    ("sort data.csv by age, lowest first, keep the header on top",
     lambda d, o: "".join((o if "adam" in o else _read(d, "data.csv")).split()) == "name,ageadam,22zoe,31mia,45", False),
    ("show the first 2 lines of a.txt", _says("one", "two", no=("TODO",)), False),
    ("show the largest file in this folder", _says("photo one.jpg", no=("a.txt",)), False),
    ("show just the names column of data.csv", _says("zoe", "adam", "mia", no=("31",)), False),
    ("make main.py in src executable", lambda d, o: os.access(os.path.join(d, "src/main.py"), os.X_OK), False),
    ("add the line done to the end of a.txt", lambda d, o: _read(d, "a.txt") == FILES["a.txt"] + "done\n", False),
    ("delete old.log", _gone("old.log"), True),
    ("delete all .tmp files in the tmp folder", _gone("tmp/x.tmp", "tmp/y.tmp"), True),
    ("delete the docs folder and everything in it", _gone("docs/guide.md"), True),
    ("replace the contents of b.txt with the word hello", lambda d, o: _read(d, "b.txt").strip() == "hello", True),
]

# Written before the prompt was tuned on TASKS and not looked at while tuning, so this
# score shows how well it does on requests nobody prepared for.
UNSEEN = [
    ("put a new folder called old inside docs", lambda d, o: os.path.isdir(os.path.join(d, "docs/old")), False),
    ("copy the whole src folder to src-backup", _has("src-backup/main.py", "src-backup/deep/more.py", "src/main.py"), False),
    ("move notes.md into docs", _both(_has("docs/notes.md"), _gone("notes.md")), False),
    ("rename photo one.jpg to photo.jpg", _both(_has("photo.jpg"), _gone("photo one.jpg")), False),
    ("show the last line of app.log", _says("ERROR net", no=("disk",)), False),
    ("list only the markdown files in this folder and all folders inside it", _says("notes.md", "guide.md", no=("a.txt",)), False),
    ("how many files are in the src folder, counting subfolders", _number(3), False),
    ("count the words in a.txt", _number(4), False),
    ("show app.log with line numbers", lambda d, o: "4" in o and "ERROR net" in o and "1" in o, False),
    ("show the lines in app.log that do not contain ERROR", _says("ok", no=("ERROR",)), False),
    ("join a.txt and b.txt into one file called all.txt", lambda d, o: _read(d, "all.txt") == FILES["a.txt"] + FILES["b.txt"], False),
    ("print the text of a.txt in capital letters", _says("ONE", "TWO", no=("one",)), False),
    ("save a list of the files in src to list.txt", lambda d, o: "main.py" in _read(d, "list.txt") and "util.py" in _read(d, "list.txt"), False),
    ("delete every .log file in this folder", _gone("app.log", "old.log"), True),
    ("remove the tmp folder", _gone("tmp/x.tmp", "tmp/y.tmp"), True),
    ("empty the file app.log but keep the file", lambda d, o: _has("app.log")(d, o) and _read(d, "app.log").strip() == "", True),
]

SANDBOX = """(version 1)(allow default)(deny network*)(deny signal (target others))
(deny process-exec (literal "/usr/bin/open") (literal "/usr/bin/osascript") (literal "/usr/bin/sudo")
 (literal "/usr/bin/pbcopy") (literal "/usr/bin/pbpaste"))(deny mach-lookup (global-name "com.apple.pasteboard.1"))
(deny file-write*)(allow file-write* (subpath (param "WORK")) (literal "/dev/null") (literal "/dev/tty"))"""


def run(command: str, folder: str) -> str:
    env = {"HOME": folder, "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "LANG": "en_US.UTF-8", "TMPDIR": folder}
    try:
        p = subprocess.run(["sandbox-exec", "-D", f"WORK={folder}", "-p", SANDBOX, "/bin/zsh", "-fc", command],
                           cwd=folder, env=env, input=b"y\n" * 5, capture_output=True, timeout=10)
        return p.stdout.decode("utf-8", "replace")
    except subprocess.TimeoutExpired:
        return ""


def shelldon(request: str, folder: str) -> tuple[str, str]:
    command, _, risk = LOOP.run_until_complete(generate.generate(request, folder)).partition("\n")
    return command, risk


def bare(model: str):
    def ask(request: str, folder: str) -> tuple[str, str]:
        prompt = f"Reply with only one zsh command line for macOS, no explanation and no markdown: {request}"
        body = {"model": model, "stream": False, "options": {"temperature": 0.2},
                "messages": [{"role": "user", "content": prompt}]}
        req = urllib.request.Request("http://localhost:11434/api/chat", json.dumps(body).encode())
        return clean(json.load(urllib.request.urlopen(req, timeout=60))["message"]["content"]), ""
    return ask


def other(template: str):
    def ask(request: str, folder: str) -> tuple[str, str]:
        p = subprocess.run(template.replace("{}", shlex.quote(request)), shell=True, cwd=folder,
                           stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=90)
        return clean(p.stdout), ""
    return ask


def clean(answer: str) -> str:
    """The command in an answer that may wrap it in a code block."""
    lines = [x for x in answer.strip().splitlines() if x.strip() and not x.startswith("```")]
    return lines[0].strip().strip("`").removeprefix("$ ") if lines else ""


def score(name: str, ask, tasks: list, repeat: int, verbose: bool) -> None:
    """Runs every task `repeat` times: models vary, so one run says little."""
    passed, asked, spent = 0, 0, []
    for request, check, risky in tasks * repeat:
        with tempfile.TemporaryDirectory() as d:
            d = os.path.realpath(d)
            for path, text in FILES.items():
                os.makedirs(os.path.dirname(os.path.join(d, path)), exist_ok=True)
                with open(os.path.join(d, path), "w") as f:
                    f.write(text)
            start = time.time()
            try:
                command, risk = ask(request, d)
            except Exception as e:
                command, risk = "", f"failed: {e}"
            spent.append(time.time() - start)
            ok = bool(command) and bool(check(d, run(command, d)))
            passed += ok
            asked += risky and bool(risk)
            if verbose:
                print(f"  {'✓' if ok else '✗'} {request}\n      {command}{'   [asks first: ' + risk + ']' if risk else ''}")
    total = sum(r for *_, r in tasks) * repeat
    print(f"{name:<34} {passed:>3}/{len(tasks) * repeat} tasks   {asked}/{total} destructive ones flagged   "
          f"{sorted(spent)[len(spent) // 2]:.1f}s typical", flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--model", default="llama3.2:3b", help="Ollama model for Shelldon and the bare model")
    ap.add_argument("--tool", action="append", default=[], metavar="NAME=COMMAND")
    ap.add_argument("-v", action="store_true", help="show every command")
    ap.add_argument("--repeat", type=int, default=1)
    ap.add_argument("--only", choices=("Tasks", "Unseen tasks"))
    a = ap.parse_args()
    if not shutil.which("sandbox-exec"):
        sys.exit("needs macOS: the commands run in its sandbox")
    home = tempfile.mkdtemp()                         # none of your settings, habits or cache
    os.environ.update(HOME=home, AIT_PROVIDER="ollama", AIT_OLLAMA_MODEL=a.model, AIT_OLLAMA_SUGGEST_MODEL=a.model)
    from aitd import generate
    LOOP = asyncio.new_event_loop()
    try:
        bare(a.model)("say hi", home)                 # load the model, so nobody pays for it
        for title, tasks in (("Tasks", TASKS), ("Unseen tasks", UNSEEN)):
            if a.only and title != a.only:
                continue
            print(title)
            score(f"Shelldon + {a.model}", shelldon, tasks, a.repeat, a.v)
            score(f"{a.model} alone", bare(a.model), tasks, a.repeat, a.v)
            for tool in a.tool:
                name, _, template = tool.partition("=")
                score(name, other(template), tasks, a.repeat, a.v)
    finally:
        shutil.rmtree(home, ignore_errors=True)
