"""Records docs/demo.svg: a real zsh, the real daemon and a model on this Mac.

    .venv/bin/python docs/record_demo.py [model]

Nothing on screen is written by hand except the typed keys. It runs in a throwaway home
folder, so none of your own settings, habits or files appear.
"""
import fcntl
import html
import os
import pty
import re
import select
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time

ROOT = os.path.realpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
ROWS, COLS = 24, 84
CW, LH, PAD, TOP = 8.43, 19, 18, 40
COLOURS = {30: "#484f58", 31: "#ff7b72", 32: "#7ee787", 33: "#e3b341", 34: "#79c0ff", 35: "#d2a8ff",
           36: "#76e3ea", 37: "#e6edf3", 90: "#7d8590"}
PLAIN = ("#e6edf3", False, False)                    # colour, bold, reversed

# keys to type, what to wait for, seconds to leave it on screen
SCENES = [
    ("cd shop\r", r"shop %", 2.0),
    ("# count the lines in each file in src\r", r"SI · [\s\S]*shop % $", 3.0),
    ("git sta", r"git status", 0.9),
    ("\x1b[C\r", r"shop % $", 1.8),
    ("git psuh\r", r"shop % $", 0.8),
    ("why\r", r"\d\.\ds[\s\S]*shop % ", 3.2),
    ("\x15", r"shop % $", 0.3),
    ("# delete all the log files here\r", r"y/n", 2.6),
    ("n", r"", 1.6),
]


class Screen:
    """As much of a terminal as zsh and Shelldon use."""

    def __init__(self):
        self.cells, self.row, self.col, self.style, self.cursor = {}, 0, 0, PLAIN, True
        self.rest = ""

    def feed(self, text: str) -> None:
        text = self.rest + text
        cut = re.search(r"\x1b(\[[?\d;]*|\][^\x07\x1b]*)?$", text)      # a sequence still arriving
        self.rest = cut[0] if cut else ""
        text = text[:len(text) - len(self.rest)]
        for m in re.finditer(r"\x1b\[([?\d;]*)([A-Za-z])|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[=>]|\x1b.|[\s\S]", text):
            self._one(m[0], m[1] or "", m[2])

    def _one(self, text: str, args: str, kind: str | None) -> None:
        n = int(args) if args.isdigit() else 1
        if kind == "A":
            self.row = max(0, self.row - n)
        elif kind == "B":
            self.row = min(ROWS - 1, self.row + n)
        elif kind == "C":
            self.col = min(COLS - 1, self.col + n)
        elif kind == "D":
            self.col = max(0, self.col - n)
        elif kind == "G":
            self.col = n - 1
        elif kind in ("K", "J"):
            for r, c in [k for k in self.cells
                         if (k[0] == self.row and k[1] >= self.col) or (kind == "J" and k[0] > self.row)]:
                del self.cells[r, c]
        elif kind == "m":
            self._sgr(args)
        elif kind in ("h", "l") and args == "?25":
            self.cursor = kind == "h"
        elif text == "\r":
            self.col = 0
        elif text == "\n":
            self._down()
        elif text == "\t":
            self.col = min(COLS - 1, self.col // 8 * 8 + 8)
        elif text == "\b":
            self.col = max(0, self.col - 1)
        elif len(text) == 1 and text >= " ":
            if self.col >= COLS:
                self.col = 0
                self._down()
            self.cells[self.row, self.col] = (text, self.style)
            self.col += 1

    def _down(self) -> None:
        if self.row < ROWS - 1:
            self.row += 1
        else:
            self.cells = {(r - 1, c): v for (r, c), v in self.cells.items() if r}

    def _sgr(self, args: str) -> None:
        fg, bold, rev = self.style
        codes = [int(x or 0) for x in args.split(";")]
        while codes:
            c = codes.pop(0)
            if c == 0:
                fg, bold, rev = PLAIN
            elif c == 1:
                bold = True
            elif c == 2:
                fg = COLOURS[90]
            elif c == 22:
                bold = False
            elif c in (7, 27):
                rev = c == 7
            elif c == 39:
                fg = PLAIN[0]
            elif c == 38 and codes[:1] == [5]:
                fg, codes = COLOURS[90] if codes[1] in (8, *range(238, 250)) else PLAIN[0], codes[2:]
            elif c in COLOURS:
                fg = COLOURS[c]
        self.style = fg, bold, rev

    def lines(self) -> list[tuple]:
        out = []
        for r in range(ROWS):
            line = [self.cells.get((r, c), (" ", PLAIN)) for c in range(COLS)]
            while line and line[-1][0] == " " and not line[-1][1][2]:
                line.pop()
            out.append(tuple(line))
        return out

    def text(self) -> str:
        rows = ["".join(ch for ch, _ in line) for line in self.lines()]
        rows[self.row] = rows[self.row].ljust(self.col)
        while len(rows) > self.row + 1 and not rows[-1]:       # a question can be below the cursor
            rows.pop()
        return "\n".join(rows)


def project(home: str) -> None:
    files = {"shop/package.json": '{"name": "shop", "description": "A small online shop",\n'
                                  ' "scripts": {"dev": "node src/server.js", "test": "node --test"}}\n',
             "shop/README.md": "# Shop\n\nA small online shop.\n", "shop/package-lock.json": "{}\n",
             "shop/src/server.js": "//\n" * 900, "shop/src/cart.js": "//\n" * 400,
             "shop/src/prices.js": "//\n" * 220, "shop/src/util.js": "//\n" * 40,
             "shop/debug.log": "x\n", "shop/server.log": "x\n",
             "shop/.gitignore": "node_modules\n*.log\n", "shop/node_modules/.keep": ""}
    for path, text in files.items():
        os.makedirs(os.path.dirname(os.path.join(home, path)), exist_ok=True)
        with open(os.path.join(home, path), "w") as f:
            f.write(text)
    git = ["git", "-C", os.path.join(home, "shop"), "-c", "user.name=demo", "-c", "user.email=demo@example.com"]
    for args in (["init", "-qb", "main"], ["add", "."], ["commit", "-qm", "First version"]):
        subprocess.run(git + args, check=True, env={"HOME": home, "PATH": os.environ["PATH"]})
    with open(os.path.join(home, "shop/src/cart.js"), "a") as f:
        f.write("// free shipping\n")


def record(model: str) -> list[tuple[float, list, tuple]]:
    home = os.path.realpath(tempfile.mkdtemp(dir="/tmp"))       # short: socket paths are limited
    project(home)
    with open(os.path.join(home, ".zshrc"), "w") as f:
        f.write(f"PS1='%1~ %% '\nunsetopt beep\nPROMPT_EOL_MARK=\nsource '{ROOT}/plugin/ai-terminal.zsh'\n")
    env = {"HOME": home, "TERM": "xterm-256color", "LANG": "en_US.UTF-8", "PATH": os.environ["PATH"],
           "AIT_SOCK": f"{home}/s", "AIT_PYTHON": sys.executable, "AIT_PROVIDER": "ollama",
           "AIT_OLLAMA_MODEL": model, "AIT_WHY_SCREEN": "0", "AIT_NEXT": "0", "PYTHONPATH": f"{ROOT}/daemon"}
    daemon = subprocess.Popen([sys.executable, "-m", "aitd"], env=env, cwd=home)
    subprocess.run(["curl", "-s", "localhost:11434/api/generate", "-d", f'{{"model": "{model}"}}'],
                   capture_output=True)                          # load the model first
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(home)
        os.execvpe("zsh", ["zsh", "-i"], env)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", ROWS, COLS, 0, 0))
    screen, frames, start = Screen(), [], time.time()
    decoder = __import__("codecs").getincrementaldecoder("utf-8")("replace")

    def watch(seconds: float, until: str | None = None, least: float = 0.0) -> bool:
        begin = time.time()
        while (now := time.time()) - begin < seconds:
            if until is not None and now - begin > least and re.search(until, screen.text()):
                return True
            if select.select([fd], [], [], 0.02)[0]:
                screen.feed(decoder.decode(os.read(fd, 9999)))
                frame = screen.lines(), (screen.row, screen.col) if screen.cursor else None
                if not frames or frames[-1][1:] != frame:
                    frames.append((time.time() - start, *frame))
        return until is None

    try:
        watch(5, r"~ % $")
        watch(1.0)
        for keys, seen, hold in SCENES:
            typed = [keys] if keys.startswith("\x1b") or len(keys) == 1 else list(keys)
            for i, key in enumerate(typed):
                if key == "\r" and i:
                    watch(0.35)
                os.write(fd, key.encode())
                watch(0.055)
            if not watch(30, seen, 0.5):
                sys.exit(f"never saw {seen!r} after {keys!r}:\n{screen.text()}")
            watch(hold)
        print(screen.text())
        frames.append((time.time() - start, *frames[-1][1:]))
    finally:
        os.kill(pid, signal.SIGKILL)
        os.waitpid(pid, 0)
        try:                                         # the plugin may have restarted the daemon
            with open(f"{home}/s.pid") as f:
                os.kill(int(f.read()), signal.SIGTERM)
        except (OSError, ValueError):
            pass
        daemon.terminate()
        daemon.wait()
        shutil.rmtree(home, ignore_errors=True)
    return frames


def spans(line: tuple) -> str:
    """One row: runs of the same style, each placed by column so the font can't drift."""
    out, c = [], 0
    while c < len(line):
        e, style = c, line[c][1]
        while e < len(line) and line[e][1] == style:
            if not style[2] and all(ch == " " for ch, _ in line[e:e + 2]) and e > c:   # wide gaps: place the next word itself
                while e < len(line) and line[e][0] == " " and line[e][1] == style:
                    e += 1
                break
            e += 1
        text, (fg, bold, rev) = "".join(ch for ch, _ in line[c:e]), style
        if rev:
            out.append(f'<rect x="{PAD + c * CW:.1f}" y="-14" width="{(e - c) * CW:.1f}" height="{LH}" fill="{fg}"/>')
            fg = "#0d1117"
        if text.strip():
            lead = len(text) - len(text.lstrip())
            body = text.strip()
            out.append(f'<text x="{PAD + (c + lead) * CW:.1f}" textLength="{len(body) * CW:.1f}" fill="{fg}"'
                       f'{" font-weight=" + chr(34) + "700" + chr(34) if bold else ""}>{html.escape(body)}</text>')
        c = e
    return "".join(out)


def svg(frames: list) -> str:
    first = frames[0][0]
    total = frames[-1][0] - first + 1.5
    shown: dict[tuple, list] = {}                     # (what, where) -> [[from, to], ...]
    for i, (at, lines, cursor) in enumerate(frames):
        end = frames[i + 1][0] - first if i + 1 < len(frames) else total
        things = [("line", r, line) for r, line in enumerate(lines) if line]
        if cursor:
            things.append(("cursor", *cursor))
        for t in things:
            times = shown.setdefault(t, [])
            if times and times[-1][1] == at - first:
                times[-1][1] = end
            else:
                times.append([at - first, end])
    body = []
    for (kind, a, b), times in shown.items():
        values, keys = ["hidden"], [0.0]
        for start, end in times:
            if end - start < 0.03:
                continue
            for value, at in (("visible", start), ("hidden", end)):
                if at / total <= keys[-1]:
                    values[-1] = value
                elif at < total:
                    values.append(value)
                    keys.append(at / total)
        if "visible" not in values:
            continue
        art = (spans(b) if kind == "line" else
               f'<rect x="{PAD + b * CW:.1f}" y="-14" width="{CW:.1f}" height="{LH - 1}" fill="#e6edf3" opacity=".55"/>')
        still = "visible" if values[-1] == "visible" else "hidden"      # without animation: the last screen
        body.append(f'<g transform="translate(0 {TOP + 14 + a * LH})" visibility="{still}">{art}'
                    f'<animate attributeName="visibility" calcMode="discrete" dur="{total:.2f}s" '
                    f'repeatCount="indefinite" values="{";".join(values)}" '
                    f'keyTimes="{";".join(f"{k:.4f}" for k in keys)}"/></g>')
    w, h = round(PAD * 2 + COLS * CW), TOP + ROWS * LH + 12
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" '
            f'aria-label="Shelldon in a terminal: a request in plain English becomes a command, a suggestion is '
            f'accepted, a failed command is explained, and a delete asks first">'
            f'<rect width="{w}" height="{h}" rx="10" fill="#0d1117"/>'
            f'<circle cx="20" cy="18" r="6" fill="#ff5f57"/><circle cx="40" cy="18" r="6" fill="#febc2e"/>'
            f'<circle cx="60" cy="18" r="6" fill="#28c840"/>'
            f'<g font-family="ui-monospace,SFMono-Regular,Menlo,Consolas,monospace" font-size="14" '
            f'xml:space="preserve">{"".join(body)}</g></svg>\n')


if __name__ == "__main__":
    picture = svg(record(sys.argv[1] if len(sys.argv) > 1 else "qwen2.5-coder:7b"))
    with open(os.path.join(ROOT, "docs", "demo.svg"), "w") as f:
        f.write(picture)
    print(f"docs/demo.svg: {len(picture) // 1024} KB")
