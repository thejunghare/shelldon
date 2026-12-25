"""Draws Shelldon's logo files next to this script:  python3 docs/logo/build.py

Everything is built from straight strokes and half rings, so the letters match the mark.
"""
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
INK, SAND, CORAL = "#16202C", "#F6EFE4", "#F0563A"


def f(x: float) -> str:
    return f"{x:.2f}".rstrip("0").rstrip(".")


def stroke(t: float, *segments) -> str:
    """The outline of a pen of width t. A segment is a line (x0, y0, x1, y1) or an arc
    (cx, cy, r, from, to) in degrees, clockwise when `to` is larger."""
    def side(h, back):
        out = []
        for s in reversed(segments) if back else segments:
            if len(s) == 4:
                x0, y0, x1, y1 = s
                n = math.hypot(x1 - x0, y1 - y0)
                dx, dy = (y1 - y0) / n * h, -(x1 - x0) / n * h
                a, b = (x0 + dx, y0 + dy), (x1 + dx, y1 + dy)
                arc = None
            else:
                cx, cy, r, d0, d1 = s
                r += h if d1 > d0 else -h
                a, b = ((cx + r * math.cos(math.radians(d)), cy + r * math.sin(math.radians(d))) for d in (d0, d1))
                arc = (r, int(abs(d1 - d0) > 180), int((d1 > d0) != back))
            if back:
                a, b = b, a
            out.append((a, b, arc))
        return out
    d, at = "", None
    for a, b, arc in side(t / 2, False) + side(-t / 2, True):
        if at is None:
            d += f"M{f(a[0])} {f(a[1])}"
        elif math.dist(at, a) > 0.01:
            d += f"L{f(a[0])} {f(a[1])}"
        d += f"A{f(arc[0])} {f(arc[0])} 0 {arc[1]} {arc[2]} {f(b[0])} {f(b[1])}" if arc else f"L{f(b[0])} {f(b[1])}"
        at = b
    return d + "Z"


def box(x, y, w, h) -> str:
    return f"M{f(x)} {f(y)}H{f(x + w)}V{f(y + h)}H{f(x)}Z"


def mark(x=0.0, y=0.0, k=1.0) -> tuple[str, str]:
    """The shell and its cursor, in a 256 box scaled by k."""
    c, m = x + 128 * k, y + 138 * k
    shell = stroke(30 * k, (c, m, 93 * k, 0, -180), (c - 24 * k, m, 69 * k, 180, 0), (c, m, 45 * k, 0, -180))
    return shell, box(c + 78 * k, m + 14 * k, 30 * k, 70 * k)


def small() -> tuple[str, str]:
    """For 32 px and below: every edge sits on a 16 px grid, so nothing blurs."""
    return (stroke(2, (8, 9, 6, 0, -180), (6, 9, 4, 180, 0), (8, 9, 2, 0, -180)), box(13, 10, 2, 4))


def word(x: float, base: float, k: float = 1.0) -> tuple[str, float]:
    """"shelldon" with its baseline at `base`; also returns where it ends."""
    t, r = 21 * k, 40.5 * k                        # stroke, and the radius of its middle line
    xh, asc = 2 * r + t, 150 * k                   # x-height, ascender
    mid, h, d = base - xh / 2, t / 2, ""

    def arch(x, top):
        a = 34 * k
        c, y = x + h + a, base - xh + h + a
        return stroke(t, (x + h, base, x + h, top)) + stroke(t, (c, y, a, 180, 360), (c + a, y, c + a, base)), 2 * a + t

    gap = 17 * k
    for ch in "shelldon":
        if ch == "s":
            q, w = (xh - t) / 4, 13 * k
            cx = x + h + q
            up, low = base - xh + h + q, base - h - q
            d += stroke(t, (cx + w, up, q, -28, -90), (cx + w, up - q, cx, up - q), (cx, up, q, -90, -270),
                        (cx, mid, cx + w, mid), (cx + w, low, q, -90, 90), (cx + w, base - h, cx, base - h),
                        (cx, low, q, 90, 152))
            x += 2 * q + w + t + gap * 0.95
        elif ch in "hn":
            part, w = arch(x, base - (asc if ch == "h" else xh))
            d += part
            x += w + gap * 0.95
        elif ch == "l":
            d += box(x, base - asc, t, asc)
            x += t + gap * 1.2
        elif ch == "e":
            c = x + h + r
            edge = math.sqrt((r + h) ** 2 - h ** 2)           # the bar ends on the letter's outer curve
            d += (f"M{f(c - r)} {f(mid - h)}H{f(c + edge)}A{f(r + h)} {f(r + h)} 0 0 1 {f(c + edge)} {f(mid + h)}"
                  f"H{f(c - r)}Z") + stroke(t, (c, mid, r, 0, -318))
            x += 2 * r + t + gap
        else:                                      # d, o
            c = x + h + r
            ring = "".join(f"M{f(c - q)} {f(mid)}A{f(q)} {f(q)} 0 1 {s} {f(c + q)} {f(mid)}A{f(q)} {f(q)} 0 1 {s} {f(c - q)} {f(mid)}Z"
                           for q, s in ((r + h, 1), (r - h, 0)))
            d += ring + (box(c + r - h, base - asc, t, asc) if ch == "d" else "")
            x += 2 * r + t + (gap * 1.2 if ch == "d" else gap)
    return d, x - gap * 0.95


def save(name: str, size: tuple, shapes: list, extra: str = "") -> None:
    paths = "".join(f'<path fill="{colour}" d="{d}"/>' for d, colour in shapes)
    with open(os.path.join(HERE, name + ".svg"), "w") as out:
        out.write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {f(size[0])} {f(size[1])}">'
                  f"<title>Shelldon</title>{extra}{paths}</svg>\n")


def main() -> None:
    for name, shell, cursor in (("", INK, CORAL), ("-dark", SAND, CORAL), ("-black", "#000", "#000"),
                                ("-white", "#fff", "#fff")):
        a, b = mark()
        save("symbol" + name, (256, 256), [(a, shell), (b, cursor)])
        letters, end = word(292, 222)
        save("logo" + name, (end + 20, 256), [(a, shell), (b, cursor), (letters, shell)])
    a, b = small()
    save("symbol-small", (16, 16), [(a, INK), (b, CORAL)])
    save("symbol-small-dark", (16, 16), [(a, SAND), (b, CORAL)])
    letters, end = word(0, 0, 0.78)
    letters, _ = word(300 - end / 2, 392, 0.78)
    a, b = mark(172, 0)
    save("logo-stacked", (600, 412), [(a, INK), (b, CORAL), (letters, INK)])
    a, b = mark(96, 92, 1.25)
    tile = f'<rect width="512" height="512" rx="114" fill="{INK}"/>'
    save("icon", (512, 512), [(a, SAND), (b, CORAL)], tile)
    _, end = word(292, 222)
    k = 0.8
    left = (1280 - (end - 20) * k) / 2
    a, b = mark(left - 20 * k, 180, k)
    letters, _ = word(left + 272 * k, 180 + 222 * k, k)
    save("social-preview", (1280, 640), [(a, SAND), (b, CORAL), (letters, SAND)],
         f'<rect width="1280" height="640" fill="{INK}"/>'
         f'<text x="640" y="470" text-anchor="middle" font-family="Helvetica Neue,Arial,sans-serif" font-size="34" '
         f'fill="{SAND}">AI help inside the Mac terminal you already have</text>')


if __name__ == "__main__":
    main()
