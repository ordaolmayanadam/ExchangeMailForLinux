#!/usr/bin/env python3
"""The monochrome tray icons (symbolic): an envelope, and the envelope with a dot at the bottom right for unread mail.

Drawn to the tray standard of the desktop they are made for:
- 22 px and 16 px, 1 px lines with round ends on the pixel centers, the glyph about 3 px (22) and 1-2 px (16) from
  the edge;
- colors only from KDE's `current-color-scheme` style (the glyph ColorScheme-Text, the dot ColorScheme-Highlight,
  as other apps' unread dots in the tray), so the panel paints them;
- the dot a filled circle at (17.5, 17.5) r=3 (22) or (12.75, 12.75) r=2.5 (16), the envelope cut back about 1 px
  around it, by its geometry: Qt's SVG renderer has no masks, and a clip path drew a black square.
The lines are written as filled outlines of 1 px lines, not strokes: GTK fills every shape of a symbolic icon.

    python3 tools/tray-symbolic.py

writes crates/postaci-app/assets/tray/{22,16}/postacitray[-unread]-symbolic.svg.
"""

import math
import pathlib

STYLE = ".ColorScheme-Text { color:#f2f2f2; } .ColorScheme-Highlight { color:#3daee9; }"
HALF = 0.5  # half the line width
CLEAR = 1.5  # from the dot's edge to the line's center
STEPS = 2000

# Per size: the envelope (left, top, right, bottom, corner radius), the flap (left, bottom tip, right) and the dot.
SPECS = {
    22: dict(box=(3.5, 5.5, 18.5, 16.5, 1.5), flap=((4.5, 7.0), (11.0, 12.0), (17.5, 7.0)), dot=((17.5, 17.5), 3.0)),
    16: dict(box=(1.5, 3.5, 14.5, 12.5, 1.5), flap=((2.5, 5.0), (8.0, 9.0), (13.5, 5.0)), dot=((12.75, 12.75), 2.5)),
}


def f(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def line(p, q):
    return ("line", p, q)


def arc(c, r, a0, a1):
    """An arc of the circle at `c`, from angle `a0` to `a1` in degrees, screen angles (y down: clockwise)."""
    return ("arc", c, r, a0, a1)


def at(seg, t):
    if seg[0] == "line":
        _, p, q = seg
        return (p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t)
    _, c, r, a0, a1 = seg
    a = math.radians(a0 + (a1 - a0) * t)
    return (c[0] + r * math.cos(a), c[1] + r * math.sin(a))


def visible(seg, dot):
    """The parts of `seg` (as parameter ranges) at least CLEAR from the dot's edge."""
    if dot is None:
        return [(0.0, 1.0)]
    runs, start = [], None
    for i in range(STEPS + 1):
        t = i / STEPS
        shown = math.dist(at(seg, t), dot[0]) >= dot[1] + CLEAR
        if shown and start is None:
            start = t
        if not shown and start is not None:
            runs.append((start, (i - 1) / STEPS))
            start = None
    if start is not None:
        runs.append((start, 1.0))
    return [(a, b) for a, b in runs if b > a]


def sweep(start, mid):
    """The SVG sweep flag of a half circle that starts in the direction `start` from its center and passes `mid`."""
    return 1 if start[0] * mid[1] - start[1] * mid[0] > 0 else 0


def cap(end, out, forward):
    """A round end at `end`: from the side `out` to the other, around the front `forward`."""
    to = (end[0] - out[0] * HALF, end[1] - out[1] * HALF)
    return f"A{f(HALF)} {f(HALF)} 0 0 {sweep(out, forward)} {f(to[0])} {f(to[1])}"


def outline(seg, t0, t1):
    """A filled 1 px line along `seg` from t0 to t1, with round ends."""
    if seg[0] == "line":
        p, q = at(seg, t0), at(seg, t1)
        length = math.dist(p, q)
        u = ((q[0] - p[0]) / length, (q[1] - p[1]) / length)
        n = (-u[1], u[0])
        a = (p[0] + n[0] * HALF, p[1] + n[1] * HALF)
        b = (q[0] + n[0] * HALF, q[1] + n[1] * HALF)
        back = (-u[0], -u[1])
        return (f"M{f(a[0])} {f(a[1])}L{f(b[0])} {f(b[1])}" + cap(q, n, u)
                + f"L{f(p[0] - n[0] * HALF)} {f(p[1] - n[1] * HALF)}" + cap(p, (-n[0], -n[1]), back) + "Z")
    _, c, r, a0, a1 = seg
    b0, b1 = a0 + (a1 - a0) * t0, a0 + (a1 - a0) * t1
    span = b1 - b0
    large = 1 if abs(span) > 180 else 0
    fwd = 1 if span > 0 else 0

    def point(radius, deg):
        a = math.radians(deg)
        return (c[0] + radius * math.cos(a), c[1] + radius * math.sin(a))

    def radial(deg):
        a = math.radians(deg)
        return (math.cos(a), math.sin(a))

    def tangent(deg, sign):
        a = math.radians(deg)
        return (-math.sin(a) * sign, math.cos(a) * sign)

    s = 1 if span > 0 else -1
    o0, o1, i0 = point(r + HALF, b0), point(r + HALF, b1), point(r - HALF, b0)
    return (f"M{f(o0[0])} {f(o0[1])}A{f(r + HALF)} {f(r + HALF)} 0 {large} {fwd} {f(o1[0])} {f(o1[1])}"
            + cap(point(r, b1), radial(b1), tangent(b1, s))
            + f"A{f(r - HALF)} {f(r - HALF)} 0 {large} {1 - fwd} {f(i0[0])} {f(i0[1])}"
            + cap(point(r, b0), (-radial(b0)[0], -radial(b0)[1]), tangent(b0, -s)) + "Z")


def envelope(spec):
    left, top, right, bottom, k = spec["box"]
    a, tip, b = spec["flap"]
    return [
        line((left + k, top), (right - k, top)), arc((right - k, top + k), k, -90, 0),
        line((right, top + k), (right, bottom - k)), arc((right - k, bottom - k), k, 0, 90),
        line((right - k, bottom), (left + k, bottom)), arc((left + k, bottom - k), k, 90, 180),
        line((left, bottom - k), (left, top + k)), arc((left + k, top + k), k, 180, 270),
        line(a, tip), line(tip, b),
    ]


def svg(size, unread):
    spec = SPECS[size]
    dot = spec["dot"] if unread else None
    # One path per piece: pieces overlap where they meet, and in one path the overlap of two that wind the other way
    # round would be left empty.
    body = [f' <path class="ColorScheme-Text" d="{outline(seg, t0, t1)}" fill="currentColor"/>'
            for seg in envelope(spec) for t0, t1 in visible(seg, dot)]
    if dot:
        (cx, cy), r = dot
        body.append(f' <circle class="ColorScheme-Highlight" cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="currentColor"/>')
    return (f'<svg width="{size}" height="{size}" version="1.1" viewBox="0 0 {size} {size}" xmlns="http://www.w3.org/2000/svg">\n'
            f' <defs>\n  <style id="current-color-scheme" type="text/css">{STYLE}</style>\n </defs>\n'
            + "\n".join(body) + "\n</svg>\n")


def main():
    out = pathlib.Path(__file__).resolve().parent.parent / "crates/postaci-app/assets/tray"
    for size in SPECS:
        (out / str(size)).mkdir(exist_ok=True)
        for unread, name in ((False, "postacitray-symbolic"), (True, "postacitray-unread-symbolic")):
            (out / str(size) / f"{name}.svg").write_text(svg(size, unread))


if __name__ == "__main__":
    main()
