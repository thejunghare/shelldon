"""The shared look of Shelldon's panels and menus.

Only the terminal's own colours are used, so it fits light and dark themes: an accent for
what you can act on, bold for what matters, dim for the rest. Keep imports light: the menu
starts on a key press.
"""
import os
import re
import unicodedata

_ANSI = re.compile(r"\033\[[0-9;]*m")
RESET = "\033[0m"
STYLES = {"bold": "\033[1m", "dim": "\033[2m", "accent": "\033[36m", "pick": "\033[1;36m",
          "good": "\033[32m", "warning": "\033[33m"}


def style(name: str, text: str) -> str:
    if not text or "NO_COLOR" in os.environ:
        return text
    return f"{STYLES[name]}{text}{RESET}"


def width(text: str) -> int:
    """Display width: ignores colour codes, counts wide characters as two columns."""
    return sum(0 if unicodedata.combining(c) or c == "\ufe0e" else
               2 if unicodedata.east_asian_width(c) in "WF" else 1 for c in _ANSI.sub("", text))


def cut(text: str, room: int) -> str:
    """Plain text shortened to `room` columns."""
    if width(text) <= room:
        return text
    out = ""
    for c in text:
        if width(out + c) > room - 1:
            break
        out += c
    return out + "…" if room > 0 else ""


def spread(left: str, right: str, room: int) -> str:
    """`left` and `right` at the two ends of `room` columns."""
    return left + " " * max(1, room - width(left) - width(right)) + right


def panel(title: str, body: list[str], cols: int, note: str = "", footer: str = "") -> list[str]:
    """A rounded frame. Body lines must already fit cols - 8."""
    inner = cols - 4                                   # between the side borders
    dim = lambda s: style("dim", s)

    def edge(left: str, name: str, extra: str, right: str) -> str:
        name = f" {name} " if name else ""
        extra = f" {extra} " if extra else ""
        fill = inner - 1 - width(name) - width(extra)
        if fill < 1:
            extra, fill = "", inner - 1 - width(name)
        return "  " + dim(left + "─") + name + dim("─" * max(0, fill)) + dim(extra + right)

    lines = [edge("╭", style("bold", cut(title, inner - 6)), note, "╮")]
    for line in ["", *body, ""]:
        lines.append("  " + dim("│") + "  " + line + " " * max(0, inner - 4 - width(line)) + "  " + dim("│"))
    lines.append(edge("╰", dim(cut(footer, inner - 6)), "", "╯"))
    return lines


def bar(value: int, most: int, room: int) -> str:
    """A horizontal bar, to an eighth of a column."""
    eighths = max(1, round(room * 8 * value / most)) if most else 0
    return "█" * (eighths // 8) + (" ▏▎▍▌▋▊▉"[eighths % 8] if eighths % 8 else "")
