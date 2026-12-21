#!/usr/bin/env python3
"""Draws stock gameplay's own item icons: scripts/item-icons.py

Each is white shapes on a 512 grid, details cut out by a mask, as the other stock icons are, so the
game can tint it. It writes each icon's SVG and metadata into stock/stock-gameplay/assets/icons/,
or into the folder given. They're CC0: attributions.md has a line for them.
"""
import json, math, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "stock/stock-gameplay/assets/icons"
AUTHOR = "WanderDelve"


def pts(points):
    return " ".join(f"{x:.1f},{y:.1f}" for x, y in points)


def poly(points, round_px=0):
    extra = f' stroke="FILL" stroke-width="{round_px}" stroke-linejoin="round"' if round_px else ""
    return f'<polygon points="{pts(points)}"{extra}/>'


def line(a, b, w, cap="round"):
    return f'<line x1="{a[0]}" y1="{a[1]}" x2="{b[0]}" y2="{b[1]}" stroke="FILL" stroke-width="{w}" stroke-linecap="{cap}"/>'


def circle(c, r):
    return f'<circle cx="{c[0]}" cy="{c[1]}" r="{r}"/>'


def ellipse(c, rx, ry, rot=0):
    return f'<ellipse cx="{c[0]}" cy="{c[1]}" rx="{rx}" ry="{ry}" transform="rotate({rot} {c[0]} {c[1]})"/>'


def rect(x, y, w, h, r=0):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}"/>'


def path(d, stroke=None):
    if stroke:
        return f'<path d="{d}" fill="none" stroke="FILL" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"/>'
    return f'<path d="{d}"/>'


def group(items, transform=""):
    t = f' transform="{transform}"' if transform else ""
    return f"<g{t}>{''.join(items)}</g>"


def icon(name, solid, cuts=(), transform=""):
    """Writes icon `name`: `solid` drawn white, `cuts` taken out of it, all under `transform`."""
    s = group(solid, transform).replace('"FILL"', '"#fff"')
    c = group(cuts, transform).replace('"FILL"', '"#000"')
    # Cuts are black: a shape without a fill of its own gets one.
    c = re.sub(r"<(polygon|circle|rect|ellipse|path)\b(?![^>]*\bfill=)", r'<\1 fill="#000"', c)
    svg = (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">'
        f'<defs><mask id="{name}-cut" maskUnits="userSpaceOnUse" x="0" y="0" width="512" height="512">'
        f'<rect width="512" height="512" fill="#fff"/>{c}</mask></defs>'
        f'<g fill="#fff" mask="url(#{name}-cut)">{s}</g></svg>'
    )
    (OUT / f"{name}.svg").write_text(svg)
    meta = json.dumps({"author": AUTHOR, "file": f"{name}.svg"}, indent=2)
    (OUT / f"{name}.json").write_text(meta + "\n")


def rot(p, deg, c=(256, 256)):
    a = math.radians(deg)
    x, y = p[0] - c[0], p[1] - c[1]
    return (c[0] + x * math.cos(a) - y * math.sin(a), c[1] + x * math.sin(a) + y * math.cos(a))


def wobble(points, amount, seed):
    """Points nudged in and out a little, for a ragged edge, the same each run."""
    out = []
    for k, (x, y) in enumerate(points):
        d = amount * math.sin(seed * 12.9898 + k * 78.233)
        out.append((x + d, y - d * 0.6))
    return out


# A hide pegged out flat: neck, forelegs, flanks, hind legs and tail.
HIDE = [
    (226, 58), (286, 58), (306, 92), (384, 70), (452, 96), (432, 142), (366, 154), (356, 190),
    (368, 318), (382, 352), (444, 392), (452, 448), (398, 440), (332, 410), (300, 452), (270, 502),
    (242, 502), (212, 452), (180, 410), (114, 440), (60, 448), (68, 392), (130, 352), (144, 318),
    (156, 190), (146, 154), (80, 142), (60, 96), (128, 70), (206, 92),
]


def scaled(points, s, at=(256, 256), c=(256, 280)):
    return [(at[0] + (x - c[0]) * s, at[1] + (y - c[1]) * s) for x, y in points]


OUT.mkdir(parents=True, exist_ok=True)

# A metal rod, faceted at its ends, with a polished groove and a band at each end.
icon(
    "metal-rod",
    [rect(56, 200, 400, 112, 18)],
    [
        line((150, 230), (360, 230), 10),
        ellipse((436, 256), 6, 44),
        line((126, 196), (126, 316), 14, "butt"),
        line((386, 196), (386, 316), 14, "butt"),
    ],
    "rotate(-45 256 256)",
)

# An insulator: a wire through a leather-bound sleeve, wrapped round in bands, a terminal at each end.
icon(
    "insulator",
    [
        rect(28, 240, 456, 32, 16),
        circle((40, 256), 30),
        circle((472, 256), 30),
        rect(108, 168, 296, 176, 40),
        rect(92, 190, 28, 132, 8),
        rect(392, 190, 28, 132, 8),
    ],
    [
        circle((40, 256), 12),
        circle((472, 256), 12),
        line((120, 180), (120, 332), 10, "butt"),
        line((392, 180), (392, 332), 10, "butt"),
    ]
    + [line((x, 170), (x + 34, 342), 11, "butt") for x in (158, 210, 262, 314)],
    "rotate(-45 256 256)",
)

# A plaque hung on a wall: scalloped corners, a border, an emblem and engraved lines.
SCALLOP = (
    "M126 136 H386 A40 40 0 0 0 426 176 V384 A40 40 0 0 0 386 424 H126 A40 40 0 0 0 86 384"
    " V176 A40 40 0 0 0 126 136 Z"
)
INNER = (
    "M138 164 H374 A28 28 0 0 0 398 188 V372 A28 28 0 0 0 374 396 H138 A28 28 0 0 0 114 372"
    " V188 A28 28 0 0 0 138 164 Z"
)
icon(
    "wall-plaque",
    [
        path(SCALLOP),
        line((256, 62), (150, 140), 14),
        line((256, 62), (362, 140), 14),
        circle((256, 58), 22),
    ],
    [
        path(INNER, 10),
        circle((256, 58), 8),
        circle((256, 232), 30),
        line((180, 296), (332, 296), 14),
        line((200, 334), (312, 334), 12),
    ],
)

# Hides, raw. A small ragged scrap of one, three legs and the neck torn off.
SCRAP = wobble(
    [(176, 120), (300, 108), (360, 86), (420, 120), (372, 170), (384, 300), (432, 360), (380, 402),
     (300, 380), (250, 430), (196, 384), (120, 410), (96, 352), (150, 300), (138, 200), (96, 150)],
    14, 3,
)
icon(
    "hide-scrap",
    [poly(SCRAP, 18)],
    [path("M200 180 q30 -14 56 0 q26 14 56 0", 9), path("M192 250 q34 -14 64 0 q30 14 64 0", 9),
     path("M200 320 q28 -14 56 0 q26 14 50 0", 9)],
)

# A hide folded in two, the fold across its middle, the folded half's legs hanging over.
icon(
    "folded-hide",
    [
        poly([(70, 220), (442, 220), (424, 330), (444, 400), (380, 430), (300, 404), (256, 470),
              (212, 404), (132, 430), (68, 400), (88, 330)], 16),
        poly([(60, 210), (452, 210), (472, 150), (420, 96), (352, 120), (300, 70), (212, 70),
              (160, 120), (92, 96), (40, 150)], 16),
    ],
    [line((40, 218), (472, 218), 16, "butt"), path("M150 300 q53 -18 106 0 q53 18 106 0", 10),
     path("M170 360 q43 -14 86 0 q43 14 86 0", 10), path("M180 150 q38 -14 76 0 q38 14 76 0", 10)],
)

# Hides stacked, three of them, edges uneven, a cord round the pile.
def slab(y, seed, shift):
    """One hide lying flat, seen from the side: a wavy layer with a leg hanging over each end."""
    top = [(70 + shift + k * 46, y + 8 * math.sin(k * 0.9 + seed)) for k in range(9)]
    bottom = [(438 + shift - k * 46, y + 62 + 5 * math.sin(k * 1.1 + seed)) for k in range(9)]
    left_leg = [(70 + shift, y + 50), (40 + shift, y + 96), (76 + shift, y + 92), (96 + shift, y + 56)]
    right_leg = [(438 + shift, y + 4), (472 + shift, y + 50), (440 + shift, y + 60), (420 + shift, y + 40)]
    return [poly(top + right_leg[1:3] + bottom + left_leg[1:3], 18)]


icon(
    "hide-stack",
    slab(320, 2, -10) + slab(226, 5, 14) + slab(132, 0, -6) + [rect(236, 100, 40, 312, 8)],
    [line((30, 212), (490, 212), 14, "butt"), line((30, 306), (490, 306), 14, "butt"),
     line((228, 100), (228, 412), 8, "butt"), line((284, 100), (284, 412), 8, "butt")],
)


# A shaggy hide, long fur all round its edge and through it.
def fur_edge(points, length):
    """The outline with a tuft out from each edge's middle."""
    out = []
    cx, cy = 256, 280
    n = len(points)
    for k in range(n):
        a, b = points[k], points[(k + 1) % n]
        out.append(a)
        mx, my = (a[0] + b[0]) / 2, (a[1] + b[1]) / 2
        dx, dy = mx - cx, my - cy
        d = math.hypot(dx, dy) or 1
        out.append((mx + dx / d * length, my + dy / d * length))
    return out


SHAGGY = scaled(HIDE, 0.82)
icon(
    "shaggy-hide",
    [poly(fur_edge(SHAGGY, 30), 8)],
    [line((x, y), (x + 18, y + 40), 9) for x, y in
     [(196, 170), (250, 150), (300, 172), (176, 250), (232, 236), (290, 250), (334, 240),
      (196, 318), (252, 306), (308, 322)]],
)

# A hide grown through with crystal, shards standing out of it.
CRYSTALS = [
    [(232, 300), (242, 210), (262, 180), (280, 216), (284, 302)],
    [(190, 330), (172, 268), (184, 248), (214, 280), (222, 330)],
    [(296, 326), (310, 268), (334, 252), (340, 276), (322, 334)],
]
icon(
    "crystal-hide",
    [poly(HIDE, 12)] + [poly(c, 6) for c in CRYSTALS],
    [poly(c, 30) for c in CRYSTALS]
    + [line((262, 200), (258, 290), 7)],
)
# The crystals cut out a gap round them, then go back in over it.
svg = (OUT / "crystal-hide.svg").read_text()
crystals = "".join(poly(c, 6) for c in CRYSTALS).replace('"FILL"', '"#fff"')
facets = "".join([line((256, 92), (250, 236), 8), line((140, 168), (172, 252), 7),
                  line((360, 170), (336, 256), 7)]).replace('"FILL"', '"#000"')
svg = svg.replace(
    "</svg>",
    f'<mask id="crystal-hide-facets" maskUnits="userSpaceOnUse" x="0" y="0" width="512" height="512">'
    f'<rect width="512" height="512" fill="#fff"/>{facets}</mask>'
    f'<g fill="#fff" mask="url(#crystal-hide-facets)">{crystals}</g></svg>',
)
(OUT / "crystal-hide.svg").write_text(svg)

# Leathers, tanned. Strips of it, four, bound in the middle.
icon(
    "leather-strips",
    [line((96 + k * 30, 440), (290 + k * 46, 64), 44) for k in range(4)] + [rect(150, 222, 236, 70, 18)],
    [line((96 + k * 30 + 22, 440), (290 + k * 46 + 22, 64), 10, "butt") for k in range(3)]
    + [line((150, 226), (386, 226), 8, "butt"), line((150, 288), (386, 288), 8, "butt")],
    "rotate(8 256 256)",
)


# A roll of it, seen from its end, tied with a strap.
def roll(cx, cy, s):
    """A roll's solid parts and cuts, centred on (cx, cy), at scale s."""
    def p(x, y):
        return (cx + (x - 256) * s, cy + (y - 256) * s)

    body = poly([p(150, 120), p(420, 120), p(420, 392), p(150, 392)])
    end = ellipse(p(150, 256), 92 * s, 136 * s)
    far = ellipse(p(420, 256), 40 * s, 136 * s)
    solid = [body, end, far]
    cuts = [ellipse(p(150, 256), (92 - 26 * k) * s, (136 - 36 * k) * s) for k in (0,)]
    spiral = (f"M{p(150, 150)[0]} {p(150, 150)[1]} "
              f"A{80 * s} {106 * s} 0 1 0 {p(150, 362)[0]} {p(150, 362)[1]} "
              f"A{56 * s} {76 * s} 0 1 0 {p(150, 196)[0]} {p(150, 196)[1]} "
              f"A{32 * s} {46 * s} 0 1 0 {p(150, 312)[0]} {p(150, 312)[1]}")
    lines = [path(spiral, 12 * s), line(p(296, 118), p(296, 394), 40 * s, "butt")]
    return solid, cuts, lines


solid, _, lines = roll(256, 256, 1.0)
icon("leather-roll", solid + [rect(266, 104, 60, 304, 12)],
     [path(roll(256, 256, 1.0)[2][0].split('d="')[1].split('"')[0], 12),
      line((266, 110), (266, 402), 8, "butt"), line((326, 110), (326, 402), 8, "butt")])

# Two rolls, one on the other.
a, _, la = roll(270, 160, 0.62)
b, _, lb = roll(240, 370, 0.62)
spiral_a = la[0].split('d="')[1].split('"')[0]
spiral_b = lb[0].split('d="')[1].split('"')[0]
icon("leather-rolls", a + b, [path(spiral_a, 9), path(spiral_b, 9),
                              line((60, 268), (470, 262), 14, "butt")])

# Folded leather, a stack of three squares, the top one stitched round its edge.
def sheet(y, h):
    return poly([(70, y + h), (190, y), (450, y), (330, y + h)], 10)


def edge(y, h):
    return poly([(70, y + h), (330, y + h), (450, y), (450, y + 28), (330, y + h + 28), (70, y + h + 28)], 6)


icon(
    "leather-stack",
    [sheet(310, 110), edge(310, 110), sheet(210, 110), edge(210, 110), sheet(100, 120)],
    [line((40, 316), (480, 316), 12, "butt"), line((40, 216), (480, 216), 12, "butt"),
     line((330, 220), (330, 470), 8, "butt"),
     f'<polygon points="{pts([(120, 208), (204, 120), (406, 120), (322, 208)])}" fill="none" '
     f'stroke="#000" stroke-width="9" stroke-dasharray="22 16"/>'],
)

# A panel of it, stitched round, a seam down its middle.
EDGE = wobble([(96, 96), (256, 82), (416, 96), (430, 256), (416, 416), (256, 430), (96, 416), (82, 256)], 8, 9)
icon(
    "stitched-leather",
    [poly(EDGE, 40)],
    [f'<polygon points="{pts(scaled(EDGE, 0.78, (256, 256), (256, 256)))}" fill="none" stroke="#000" '
     f'stroke-width="11" stroke-dasharray="24 18" stroke-linejoin="round"/>',
     path("M256 120 q-26 68 0 136 q26 68 0 136", 14)]
    + [line((236, y), (276, y + 6), 8) for y in (150, 196, 242, 288, 334)],
)

# Scraps of leather, torn and scattered.
PIECES = [
    wobble([(60, 120), (190, 90), (220, 180), (130, 230), (70, 200)], 10, 1),
    wobble([(260, 70), (420, 92), (440, 196), (330, 230), (280, 170)], 10, 2),
    wobble([(80, 290), (220, 260), (250, 400), (160, 450), (70, 400)], 10, 3),
    wobble([(290, 280), (440, 270), (460, 420), (360, 450), (300, 380)], 10, 4),
]
icon(
    "leather-scraps",
    [poly(p, 14) for p in PIECES],
    [line((300, 120), (400, 140), 9), line((110, 320), (200, 300), 9),
     f'<polyline points="{pts([(330, 310), (420, 302), (432, 400)])}" fill="none" stroke="#000" '
     f'stroke-width="9" stroke-dasharray="18 14"/>'],
)
