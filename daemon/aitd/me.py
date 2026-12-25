"""`ait me`: what Shelldon has learned about how you use the terminal."""
import os
import shutil

from . import habits, ui

ALIAS_AFTER = 10            # suggest an alias for something typed this often


def _aliases(commands: list[tuple[str, int]]) -> list[tuple[str, str, int]]:
    """Short names for long commands you type a lot, that aren't taken."""
    found, used = [], set()
    for command, n in commands:
        words = command.split()
        if n < ALIAS_AFTER or len(words) < 2 or len(command) < 8 or "'" in command:
            continue
        name = "".join(w.lstrip("-")[:1] for w in words if w.lstrip("-")[:1].isalpha()).lower()
        if len(name) < 2 or name in used or shutil.which(name):
            continue
        used.add(name)
        found.append((name, command, n))
    return found


def page(cols: int = 80) -> str:
    cols = max(50, min(cols, 84))
    room = cols - 8
    s = habits.summary()
    if s["total"] < 5:
        return "\n".join(["", *ui.panel("How you use the terminal", [
            "Nothing learned yet. Use your terminal as usual,", "then run ait me again."], cols), ""])
    body: list[str] = []

    def heading(text: str) -> None:
        body.extend([""] * bool(body) + [ui.style("dim", text.upper())])

    heading("You run most")
    tools = s["tools"][:6]
    name_w = max(ui.width(t) for t, _ in tools)
    for tool, n in tools:
        count = str(n)
        space = room - name_w - 8
        body.append(f"{tool.ljust(name_w)}  " + ui.style("accent", ui.bar(n, tools[0][1], space).ljust(space))
                    + "  " + ui.style("dim", count.rjust(4)))

    favourites = habits.favourites(least=3)[:5]
    if favourites:
        heading("Favourite commands")
        body += [ui.spread(ui.cut(c, room - 8), ui.style("dim", f"{n}×"), room) for c, n in favourites]
    if s["pairs"]:
        heading("One after the other")
        for a, b, n in s["pairs"][:4]:
            half = (room - 12) // 2
            body.append(ui.spread(f"{ui.cut(a, half)} {ui.style('dim', '→')} {ui.style('accent', ui.cut(b, half))}",
                                  ui.style("dim", f"{n}×"), room))
    if s["folders"]:
        heading("Where you work")
        home = os.path.expanduser("~")
        for folder, n in s["folders"][:4]:
            short = "~" + folder[len(home):] if (folder + "/").startswith(home + "/") else folder
            body.append(ui.spread(ui.cut(short, room - 8), ui.style("dim", f"{n}×"), room))
    aliases = _aliases(habits.favourites())[:3]
    if aliases:
        heading("Save some typing")
        for name, command, _ in aliases:
            body.append(ui.cut(f"alias {name}='{command}'", room))
    note = f"{s['total']} commands"
    return "\n".join(["", *ui.panel("How you use the terminal", body, cols, note,
                                    "only on this Mac · ait forget"), ""])
