"""A menu under the prompt: arrows or typing to choose, Return to take it.

    python -m aitd.menu next <payload> [filter]    commands you might want now
    python -m aitd.menu actions                    what `ait` can do
    python -m aitd.menu providers                  AI providers, for `ait use`

Draws on the terminal itself and prints only the choice, so shells can capture it. Exits 1
when closed without choosing. Imports stay light: this starts on a key press.
"""
import os
import re
import select
import sys
from dataclasses import dataclass, field

from . import client, ui

ROWS = 9
FIELD_SEP = "\x1f"
ACTIONS = [("why", "Explain what just went wrong"), ("here", "Describe this project"),
           ("me", "How you use the terminal"), ("use", "Choose an AI provider"),
           ("models", "Find the fastest model"), ("doctor", "Check the setup"),
           ("update", "Get the latest version"), ("log", "Show the daemon's log")]


@dataclass
class Item:
    value: str                       # what is chosen
    note: str = ""                   # shown dimmed on the right
    section: str = ""
    mark: str = ""                   # a warning sign, for commands that can lose data


@dataclass
class Menu:
    title: str
    items: list[Item]
    query: str = ""
    at: int = 0
    top: int = 0
    shown: list[Item] = field(default_factory=list)

    def __post_init__(self) -> None:
        self.filter()

    def filter(self) -> None:
        """Every typed word must appear; matches at the start of the command come first."""
        words = self.query.lower().split()
        found = [i for i in self.items if all(w in f"{i.value} {i.note}".lower() for w in words)]
        if words:
            found.sort(key=lambda i: not i.value.lower().startswith(self.query.lower().strip()))
        self.shown, self.at, self.top = found, 0, 0

    def key(self, k: str) -> str | None:
        """Handles a key; returns "take" or "close" when the menu is done."""
        if k in ("\r", "\n", "\t", "\x1b[C", "\x1bOC"):
            return "take" if self.shown else None
        if k in ("\x1b", "\x03", "\x07", "\x04"):
            return "close"
        if k in ("\x1b[A", "\x1bOA", "\x10") and self.shown:
            self.at = (self.at - 1) % len(self.shown)
        elif k in ("\x1b[B", "\x1bOB", "\x0e") and self.shown:
            self.at = (self.at + 1) % len(self.shown)
        elif k in ("\x7f", "\x08"):
            if not self.query:
                return "close"
            self.query = self.query[:-1]
            self.filter()
        elif k == "\x15":
            self.query = ""
            self.filter()
        elif k.isprintable():
            self.query += k
            self.filter()
        return None

    def draw(self, cols: int, rows: int = ROWS) -> list[str]:
        cols = max(40, min(cols, 84))
        room = cols - 8
        self.top = min(max(self.top, self.at - rows + 1), self.at)
        body = [ui.style("pick", "› ") + (self.query + ui.style("dim", "▏") if self.query
                                          else ui.style("dim", "type to filter")), ""]
        section = None
        for n, item in enumerate(self.shown[self.top:self.top + rows], self.top):
            if item.section != section and not self.query:
                section = item.section
                if section:
                    body.append(ui.style("dim", section.upper()))
            picked = n == self.at
            note = ui.cut(item.note, room // 2)
            name = ui.cut(item.value, room - 3 - ui.width(note) - (3 if item.mark else 0))
            left = (ui.style("pick", "▌ " + name) if picked else "  " + name) \
                + (ui.style("warning", " " + item.mark) if item.mark else "")
            body.append(ui.spread(left, note if picked else ui.style("dim", note), room))
        if not self.shown:
            body.append(ui.style("dim", "  Nothing matches. Backspace to widen."))
        count = f"{self.at + 1} of {len(self.shown)}" if len(self.shown) > rows else ""
        return ui.panel(self.title, body, cols, count, "↑↓ move · ⏎ choose · esc close")


def _keys(fd: int) -> list[str]:
    """The keys waiting on the terminal; an escape sequence counts as one."""
    data = os.read(fd, 1024)
    if data == b"\x1b" and select.select([fd], [], [], 0.03)[0]:
        data += os.read(fd, 1024)
    return re.findall(r"\x1b(?:\[[0-9;]*[A-Za-z~]|O[A-Za-z])?|[\s\S]", data.decode("utf-8", "ignore"))


def run(menu: Menu) -> str | None:
    """Shows the menu below the cursor's line, and leaves the screen as it was."""
    import termios
    import tty
    fd = os.open("/dev/tty", os.O_RDWR)
    before = termios.tcgetattr(fd)
    size = os.get_terminal_size(fd)
    # Room for the frame, filter and headings; short windows get a shorter list.
    rows = max(3, min(ROWS, size.lines - 12))
    height = 0

    def put(text: str) -> None:
        os.write(fd, text.encode())

    try:
        tty.setraw(fd)
        put("\x1b[?25l")
        while True:
            lines = menu.draw(size.columns, rows)[:size.lines - 2]
            # Down one row at a time, so the window scrolls if the prompt is at the bottom.
            put("".join("\r\n\x1b[K" + line for line in lines) + "\x1b[J" + f"\x1b[{len(lines)}A\r")
            height = len(lines)
            for k in _keys(fd):
                if done := menu.key(k):
                    return menu.shown[menu.at].value if done == "take" else None
    finally:
        if height:
            put("\r\n\x1b[J\x1b[A")
        put("\x1b[?25h")
        termios.tcsetattr(fd, termios.TCSADRAIN, before)
        os.close(fd)


def _items(reply: str) -> list[Item]:
    return [Item(*(line.split(FIELD_SEP) + [""] * 3)[:4]) for line in reply.splitlines() if line]


def main() -> int:
    kind, *args = sys.argv[1:] or ["actions"]
    if kind == "actions":
        menu = Menu("Shelldon", [Item(v, n) for v, n in ACTIONS])
    else:
        request, title = ("providers", "Choose an AI") if kind == "providers" else ("menu", "What next?")
        reply = client.request(request, args[0] if args else "", start=True, timeout=10)
        if reply.startswith("ERR:"):
            print(reply, file=sys.stderr)
            return 2
        menu = Menu(title, _items(reply), query=args[1] if len(args) > 1 else "")
    choice = run(menu)
    if choice is None:
        return 1
    print(choice)
    return 0


if __name__ == "__main__":
    sys.exit(main())
