#!/usr/bin/env python3
"""Draws the app's icon, and writes it in each form the app's builds take: scripts/icon.py

An axe in flat triangles on dark rock, with an ember glow from the bottom right. It writes:
  crates/wanderdelve/icon/icon.svg     the drawing
  crates/wanderdelve/icon/window.png   for a window, its corners rounded
  crates/wanderdelve/icon/dock.png     for a Mac's Dock, with the room round it the Dock's icons have
  crates/wanderdelve-android/res/      an adaptive icon: the axe, the rock, and the axe in one colour
The PNGs need rsvg-convert, from librsvg.
"""
import math
import pathlib
import random
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
DESKTOP = ROOT / "crates/wanderdelve/icon"
ANDROID = ROOT / "crates/wanderdelve-android/res"
SIDE = 512
# An adaptive icon shows the middle 72 of its 108 units, and moves and crops the rest.
PAST = SIDE / 4
# A line round each triangle in its own colour, so no seams show between them however small it's drawn.
EDGE = 2


def mix(a, b, t):
    """The colour `t` of the way from `a` to `b`."""
    a, b = ([int(c[i : i + 2], 16) for i in (1, 3, 5)] for c in (a, b))
    return "#%02x%02x%02x" % tuple(max(0, min(255, round(x + (y - x) * t))) for x, y in zip(a, b))


def ember(x, y, random):
    """The rock's colour at (x, y): lit by the embers, and darker away from them."""
    d = math.hypot(x - 400, y - 430) / 560
    lit = mix("#e0662c", "#5a2440", min(1, d * 2.1))
    return mix(lit, "#17182f", max(0, min(1, d * 1.75 - 0.42 + random.uniform(-0.07, 0.07))))


def triangles(corners, cells, rng):
    """The triangles of these cells of a grid of `corners`, each coloured by its middle."""
    out = []
    for i, j in cells:
        a, b, c, d = corners[i, j], corners[i + 1, j], corners[i + 1, j + 1], corners[i, j + 1]
        for t in ((a, b, c), (a, c, d)) if (i + j) % 2 else ((a, b, d), (b, c, d)):
            x, y = (sum(p[k] for p in t) / 3 for k in (0, 1))
            out.append((t, ember(x, y, rng)))
    return out


def rock():
    """The rock over the icon, then what's past its edges, for an adaptive icon to move into."""
    n, out = 6, 2
    cell = SIDE / n
    rng = random.Random(11)
    inside = range(n + 1)

    def corner(i, j, rng, still):
        jog = [0 if k in still else rng.uniform(-0.3, 0.3) for k in (i, j)]
        return ((i + jog[0]) * cell, (j + jog[1]) * cell)

    corners = {(i, j): corner(i, j, rng, (0, n)) for i in inside for j in inside}
    icon = triangles(corners, [(i, j) for i in range(n) for j in range(n)], rng)
    rng = random.Random(12)
    for i in range(-out, n + out + 1):
        for j in range(-out, n + out + 1):
            if (i, j) not in corners:
                corners[i, j] = corner(i, j, rng, (0, n))
    round_it = [
        (i, j)
        for i in range(-out, n + out)
        for j in range(-out, n + out)
        if not (0 <= i < n and 0 <= j < n)
    ]
    # Under it all, for where the outermost triangles don't reach.
    low, high = -PAST, SIDE + PAST
    under = ([(low, low), (high, low), (high, high), (low, high)], "#2b1c36")
    return icon, [under, *triangles(corners, round_it, rng)]


def axe():
    """The axe, head up and leaning right, one blade steel and the other in the embers' light."""
    out = [
        # The haft.
        ([(-17, -176), (0, -190), (0, 196), (-19, 184)], "#6b3f2c"),
        ([(17, -176), (0, -190), (0, 196), (19, 184)], "#a8643a"),
    ]
    for y in (70, 96, 122):
        out.append(([(-20, y), (0, y + 8), (0, y + 24), (-20, y + 16)], "#332033"))
        out.append(([(20, y), (0, y + 8), (0, y + 24), (20, y + 16)], "#5b3440"))
    out.append(([(-24, 176), (0, 190), (0, 214), (-18, 204)], "#59607c"))
    out.append(([(24, 176), (0, 190), (0, 214), (18, 204)], "#e8a06a"))

    def blade(s, body, edge):
        root = [(s * 20, -142), (s * 20, -102), (s * 20, -60)]
        belly = [(s * 112, -176), (s * 128, -101), (s * 112, -28)]
        # Its edge, chipped.
        lip = [(146, -208), (163, -158), (152, -141), (169, -118), (168, -82), (161, -46), (146, 4)]
        lip = [(s * x, y) for x, y in lip]
        shapes = [
            (root[0], belly[0], root[1]),
            (belly[0], belly[1], root[1]),
            (root[1], belly[1], belly[2]),
            (root[1], belly[2], root[2]),
        ]
        out.extend(zip(shapes, body))
        shapes = [
            (belly[0], lip[0], lip[1]),
            (belly[0], lip[1], lip[2]),
            (belly[0], lip[2], belly[1]),
            (lip[2], lip[3], belly[1]),
            (lip[3], lip[4], belly[1]),
            (belly[1], lip[4], lip[5]),
            (belly[1], lip[5], belly[2]),
            (lip[5], lip[6], belly[2]),
        ]
        out.extend((t, edge[k % len(edge)]) for k, t in enumerate(shapes))

    blade(-1, ["#8d97b8", "#6f799d", "#565f85", "#454c70"], ["#eef2fb", "#cfd7ea", "#b4bed8"])
    blade(1, ["#c9a59a", "#b98478", "#d08a5e", "#e09a58"], ["#fff0cf", "#ffd795", "#ffc06a"])
    # What holds the blades, and the gem in it.
    out.append(([(-27, -152), (0, -166), (0, -42), (-27, -50)], "#343a58"))
    out.append(([(27, -152), (0, -166), (0, -42), (27, -50)], "#7c5560"))
    out.append(([(-9, -102), (0, -116), (0, -88)], "#ff9a3c"))
    out.append(([(9, -102), (0, -116), (0, -88)], "#ffd27a"))

    turn, scale = math.radians(34), 0.86
    cos, sin = math.cos(turn) * scale, math.sin(turn) * scale
    return [([(236 + x * cos - y * sin, 274 + x * sin + y * cos) for x, y in t], c) for t, c in out]


def svg(shapes, frame=(0, 0, SIDE), round_by=0):
    """`shapes` as an SVG of the square `frame`, the drawing's corners rounded by `round_by`."""
    x, y, side = frame
    polygons = "\n".join(
        f'<polygon points="{" ".join(f"{px:.1f},{py:.1f}" for px, py in t)}" fill="{c}" '
        f'stroke="{c}" stroke-width="{EDGE}" stroke-linejoin="round"/>'
        for t, c in shapes
    )
    if round_by:
        polygons = (
            f'<clipPath id="round"><rect width="{SIDE}" height="{SIDE}" rx="{round_by}"/></clipPath>\n'
            f'<g clip-path="url(#round)">\n{polygons}\n</g>'
        )
    box = f"{x:g} {y:g} {side:g} {side:g}"
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}">\n{polygons}\n</svg>\n'


def png(path, px, drawing):
    subprocess.run(
        ["rsvg-convert", "-w", str(px), "-h", str(px), "-o", path], input=drawing.encode(), check=True
    )


def vector(path, says, shapes, one_colour=False):
    """`shapes` as an Android drawing, with the room an adaptive icon has round what shows."""
    whole = SIDE + 2 * PAST
    lines = [
        '<?xml version="1.0" encoding="utf-8"?>',
        f"<!-- {says} scripts/icon.py draws it. -->",
        '<vector xmlns:android="http://schemas.android.com/apk/res/android"',
        '    android:width="108dp" android:height="108dp"',
        f'    android:viewportWidth="{whole:g}" android:viewportHeight="{whole:g}">',
    ]
    for t, c in shapes:
        points = [(x + PAST, y + PAST) for x, y in t]
        if all(not 0 <= x <= whole or not 0 <= y <= whole for x, y in points):
            continue
        d = "M" + "L".join(f"{x:.1f},{y:.1f}" for x, y in points) + "Z"
        if one_colour:
            # The phone gives the colour, and how light each side is comes through it.
            red, green, blue = (int(c[i : i + 2], 16) for i in (1, 3, 5))
            light = (0.3 * red + 0.59 * green + 0.11 * blue) / 255
            paint = f'android:fillColor="#ffffff" android:fillAlpha="{0.4 + 0.6 * light:.2f}"'
        else:
            paint = (
                f'android:fillColor="{c}" android:strokeColor="{c}" '
                f'android:strokeWidth="{EDGE}" android:strokeLineJoin="round"'
            )
        lines.append(f'  <path {paint} android:pathData="{d}" />')
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join([*lines, "</vector>", ""]))


def main():
    back, past = rock()
    front = axe()
    DESKTOP.mkdir(parents=True, exist_ok=True)
    (DESKTOP / "icon.svg").write_text(svg(back + front))
    png(DESKTOP / "window.png", 256, svg(back + front, round_by=96))
    # A Mac's icons fill 824 of their 1024 units, with corners of 185.
    room = SIDE * 100 / 824
    png(DESKTOP / "dock.png", 512, svg(back + front, (-room, -room, SIDE + 2 * room), SIDE * 185 / 824))
    vector(ANDROID / "drawable/icon_back.xml", "The rock behind the app's icon.", past + back)
    vector(ANDROID / "drawable/icon_front.xml", "The axe on the app's icon.", front)
    vector(
        ANDROID / "drawable/icon_one_colour.xml",
        "The axe in one colour, for phones that tint icons to match their theme.",
        front,
        one_colour=True,
    )


if __name__ == "__main__":
    main()
