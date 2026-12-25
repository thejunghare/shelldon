"""Runs the zsh plugin in a real terminal with a fake daemon, and checks what stays on
screen. Text can be sent correctly and still be wiped by the next prompt redraw."""
import fcntl
import os
import pty
import re
import select
import shutil
import signal
import socket
import struct
import sys
import tempfile
import termios
import threading
import time
import unittest

PLUGIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "plugin", "ai-terminal.zsh")
WIDTH = 100


def render(data: bytes) -> str:
    """The screen after `data`: just the escape sequences zsh uses for line editing."""
    cells, row, col = {}, 0, 0
    for m in re.finditer(r"\x1b\[([?\d;]*)([A-Za-z])|\x1b.|[\s\S]", data.decode("utf-8", "replace")):
        text, n, kind = m[0], int(m[1]) if (m[1] or "").isdigit() else 1, m[2]
        if kind == "A":
            row = max(0, row - n)
        elif kind == "C":
            col += n
        elif kind == "D":
            col = max(0, col - n)
        elif kind in ("K", "J"):
            for r, c in [k for k in cells if (k[0] == row and k[1] >= col) or (kind == "J" and k[0] > row)]:
                del cells[r, c]
        elif text == "\r":
            col = 0
        elif text == "\n":
            row += 1
        elif text == "\b":
            col = max(0, col - 1)
        elif len(text) == 1 and text >= " ":
            if col >= WIDTH:
                row, col = row + 1, 0
            cells[row, col] = text
            col += 1
    rows = max((r for r, _ in cells), default=-1) + 1
    return "\n".join("".join(cells.get((r, c), " ") for c in range(WIDTH)).rstrip() for r in range(rows))


@unittest.skipUnless(shutil.which("zsh"), "needs zsh")
class ScreenTest(unittest.TestCase):
    def _serve(self, server):
        while True:
            try:
                conn, _ = server.accept()
            except OSError:
                return
            data = b""
            while data.count(b"\0") < 3 and (chunk := conn.recv(4096)):
                data += chunk
            kind, _, payload = (data.split(b"\0") + [b""] * 3)[:3]
            reply = b""
            if kind == b"next":
                reply = b"\x1f" + (b"PROJECT LINE" if payload.split(b"\x1f")[3] == b"1" else b"")
            elif kind == b"ping":
                reply = b"pong build=99999999999"
            elif kind == b"menu":
                reply = "npm start\x1f9×\x1fOften\x1f\ngit status\x1f3×\x1fOften\x1f".encode()
            elif kind == b"complete":
                reply = b"tatus" if payload == b"git s" else b""
            elif kind.startswith(b"explain"):
                time.sleep(0.2)                      # long enough for "Explaining…" to show
                reply = b"  EXPLANATION"
            elif kind == b"generate":
                time.sleep(0.2)
                reply = b"echo hello\n"
            try:
                conn.sendall(reply)
            except OSError:
                pass                                 # the shell stopped waiting
            conn.close()

    STEPS = ((b"cd shop\r", b"PROJECT LINE"), (b"ls -l", b"l"),
             (b"\x05", rb"\d\.\ds"), (b"\x15# say hello\r", rb"\nhello"))

    def _session(self, prompt: str, steps: tuple = STEPS, settings: str = "") -> str:
        with tempfile.TemporaryDirectory(dir="/tmp") as d:      # short: socket paths are limited
            os.mkdir(os.path.join(d, "shop"))
            with open(os.path.join(d, ".zshrc"), "w") as f:
                f.write(f"PS1={prompt}\nunsetopt beep\n{settings}\nsource '{PLUGIN}'\n")
            server = socket.socket(socket.AF_UNIX)
            server.bind(os.path.join(d, "s"))
            server.listen(20)
            threading.Thread(target=self._serve, args=(server,), daemon=True).start()
            env = {"HOME": d, "TERM": "xterm-256color", "LANG": "en_US.UTF-8", "PATH": os.environ["PATH"],
                   "AIT_SOCK": os.path.join(d, "s"), "AIT_PYTHON": sys.executable}
            pid, fd = pty.fork()
            if pid == 0:
                os.chdir(d)
                os.execvpe("zsh", ["zsh", "-i"], env)
            fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 50, WIDTH, 0, 0))
            out = b""

            def until(pattern: bytes, start: int) -> None:
                nonlocal out
                end = time.time() + 10
                while time.time() < end and not re.search(pattern, out[start:]):
                    if select.select([fd], [], [], 0.05)[0]:
                        out += os.read(fd, 9999)
                settle = time.time() + 0.3           # let the redraw that follows happen
                while time.time() < settle:
                    if select.select([fd], [], [], 0.05)[0]:
                        out += os.read(fd, 9999)
            try:
                until(rb"\x1b\[\?2004h", 0)
                for keys, seen in steps:
                    start = len(out)
                    os.write(fd, keys)
                    until(seen, start)
            finally:
                os.kill(pid, signal.SIGKILL)
                os.waitpid(pid, 0)
                os.close(fd)
                server.close()
            return render(out)

    def test_printed_lines_survive_the_redraw(self):
        for name, prompt in (("one line", "'%% '"), ("two lines", "$'folder\\n%% '")):
            with self.subTest(prompt=name):
                screen = self._session(prompt)
                for line in (r"  PROJECT LINE", r"  EXPLANATION", r"  \d\.\ds", r"  SI · \d\.\ds", r"hello",
                             r"% ls -l", r"% # say hello", r"% echo hello"):
                    self.assertRegex(screen, rf"(?m)^{line}$", screen)
                self.assertEqual(screen.count("% echo hello"), 1, screen)      # and the request isn't replaced
                self.assertNotIn("Thinking", screen)
                self.assertNotIn("Explaining", screen)

    def test_menu_opens_filters_and_leaves_a_clean_screen(self):
        steps = ((b"echo before\r", rb"before\r\n[\s\S]*2004h"), (b"\t", b"esc close"))
        screen = self._session("'%% '", steps)
        for text in ("What next\\?", "▌ npm start +9×", "  git status +3×"):
            self.assertRegex(screen, text, screen)
        for keys, line in ((b"\x1b[B\r", "% git status"), (b"sta 3\r", "% git status"), (b"\x1b", "%")):
            with self.subTest(keys=keys):
                screen = self._session("'%% '", (*steps, (keys, rb"25h")))
                self.assertEqual(screen.splitlines(), ["% echo before", "before", line], screen)

    def test_tab_completes_or_accepts_the_ghost(self):
        steps = ((b"git s", b"tatus"), (b"\t", b"tatus"), (b"\x01\x0becho [\x19]", b"]"))
        self.assertIn("echo [git status]", self._session("'%% '", steps, "AIT_TAB_ACCEPT=1"))
        steps = ((b"cd sh", b"h"), (b"\t", b"op"), (b"\x01\x0becho [\x19]", b"]"))
        self.assertIn("echo [cd shop", self._session("'%% '", steps))


if __name__ == "__main__":
    unittest.main()
