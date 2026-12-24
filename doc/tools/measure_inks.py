#!/usr/bin/env python3
"""Measure the panel inks from the panel photo, corrected for its uneven light.

The brightness of the bare paper is fitted over the whole panel, then every ink
sample is divided by the paper brightness at its own position. The result is
compared with the datasheet. Needs Pillow only.

    python3 doc/tools/measure_inks.py [annotated.png]
"""
import math
import statistics
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageOps

ROOT = Path(__file__).resolve().parents[2]
PHOTO = ROOT / "screen_real_feedback/20261224_102932.jpg"

# Sample positions are in a 528 x 820 view of the panel. This is where that view
# sits in the upright 3000 x 4000 photo. All positions are specific to this photo.
SCALE, LEFT, TOP = 3.9084375, 937.0, 741.8125
VIEW = (528, 820)

PAPER = [
    (160, 50), (80, 50), (230, 50), (80, 110), (80, 200), (100, 225), (180, 232),
    (240, 225), (255, 130), (100, 330), (80, 400), (90, 440), (180, 450), (240, 440),
    (275, 420), (180, 490), (90, 500), (240, 490), (90, 590), (100, 660), (180, 655),
    (230, 640), (260, 650), (160, 710), (110, 720), (110, 770), (200, 765), (280, 740),
    (270, 690), (280, 520), (415, 170), (370, 190), (415, 190), (455, 190), (415, 215),
    (330, 60), (335, 400), (338, 520), (345, 640),
]  # fmt: skip
INKS = {
    "black": [(405, 90), (370, 110), (440, 70)],
    "white": [(415, 190)],
    "green": [(180, 327), (150, 290), (220, 370), (410, 285)],
    "blue": [(415, 382), (385, 390), (455, 375)],
    "red": [(170, 143), (140, 170), (200, 120), (422, 485)],
    "yellow": [(218, 707), (205, 720), (232, 695), (427, 585)],
    "orange": [(175, 590), (150, 560), (150, 630), (432, 685)],
}
DATASHEET = {
    "black": (17.6, 8.3, -8.9),
    "white": (70.6, -0.4, 2.4),
    "green": (38.3, -26.0, 13.4),
    "blue": (28.0, 9.2, -25.0),
    "red": (37.6, 35.9, 17.4),
    "yellow": (65.5, -6.7, 46.4),
    "orange": (44.4, 30.0, 24.9),
}
# Open paper, used as the light of the "as photographed" view.
REFERENCE_PAPER = (175, 153, 146)
# A paper sample further than this from the fitted light is not bare paper.
MAX_RESIDUAL = 0.12


def to_linear(v):
    v /= 255
    return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4


def to_srgb(v):
    v = max(0.0, min(1.0, v))
    return round(255 * (12.92 * v if v <= 0.0031308 else 1.055 * v ** (1 / 2.4) - 0.055))


def lab_to_linear(lab):
    d = 6 / 29
    f = lambda t: t**3 if t > d else 3 * d * d * (t - 4 / 29)
    fy = (lab[0] + 16) / 116
    x, y, z = 0.95047 * f(fy + lab[1] / 500), f(fy), 1.08883 * f(fy - lab[2] / 200)
    return (
        3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
        -0.9692660 * x + 1.8760108 * y + 0.0415560 * z,
        0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
    )


def oklab(c):
    l = (0.4122214708 * c[0] + 0.5363325363 * c[1] + 0.0514459929 * c[2]) ** (1 / 3)
    m = (0.2119034982 * c[0] + 0.6806995451 * c[1] + 0.1073969566 * c[2]) ** (1 / 3)
    s = (0.0883024619 * c[0] + 0.2817188376 * c[1] + 0.6299787005 * c[2]) ** (1 / 3)
    return (
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    )


def distance(a, b):
    return math.dist(oklab(a), oklab(b))


def sample(photo, x, y, r):
    box = (LEFT + (x - r) * SCALE, TOP + (y - r) * SCALE, LEFT + (x + r) * SCALE, TOP + (y + r) * SCALE)
    raw = photo.crop(tuple(int(v) for v in box)).resize((40, 40), Image.BOX).tobytes()
    return tuple(statistics.median(to_linear(v) for v in raw[c::3]) for c in range(3))


def solve(a, b):
    rows = [row[:] + [v] for row, v in zip(a, b)]
    n = len(rows)
    for i in range(n):
        p = max(range(i, n), key=lambda r: abs(rows[r][i]))
        rows[i], rows[p] = rows[p], rows[i]
        for r in range(n):
            if r != i:
                f = rows[r][i] / rows[i][i]
                rows[r] = [u - f * v for u, v in zip(rows[r], rows[i])]
    return [rows[i][n] / rows[i][i] for i in range(n)]


def terms(x, y):
    x, y = (x - 264) / 264, (y - 410) / 410
    return [1, x, y, x * x, x * y, y * y]


def fit_light(points, values):
    """Second-degree surface of the logarithm of the paper brightness."""
    keep = list(range(len(points)))
    for _ in range(4):
        surface = []
        for c in range(3):
            rows = [terms(*points[i]) for i in keep]
            logs = [math.log(values[i][c]) for i in keep]
            normal = [[sum(r[a] * r[b] for r in rows) for b in range(6)] for a in range(6)]
            surface.append(solve(normal, [sum(r[a] * t for r, t in zip(rows, logs)) for a in range(6)]))
        light = lambda x, y, s=surface: tuple(
            math.exp(sum(k * t for k, t in zip(s[c], terms(x, y)))) for c in range(3)
        )
        off = [max(abs(math.log(v[c] / light(*p)[c])) for c in range(3)) for p, v in zip(points, values)]
        keep = [i for i, o in enumerate(off) if o < MAX_RESIDUAL]
    return light, keep, max(off[i] for i in keep)


def main():
    photo = ImageOps.exif_transpose(Image.open(PHOTO)).convert("RGB")
    light, keep, worst = fit_light(PAPER, [sample(photo, *p, 5) for p in PAPER])
    print(f"paper samples kept: {len(keep)} of {len(PAPER)}, largest residual {100 * worst:.0f} %")
    corners = {"top left": (60, 60), "top right": (470, 60), "bottom left": (90, 780), "bottom right": (470, 740)}
    for name, at in corners.items():
        print(f"  paper light {name:12} {tuple(map(to_srgb, light(*at)))}")

    white = lab_to_linear(DATASHEET["white"])
    data = {n: tuple(a / b for a, b in zip(lab_to_linear(lab), white)) for n, lab in DATASHEET.items()}
    paper = tuple(to_linear(v) for v in REFERENCE_PAPER)
    measured = {}
    for name, points in INKS.items():
        ratios = [[a / b for a, b in zip(sample(photo, *p, 6), light(*p))] for p in points]
        measured[name] = tuple(statistics.median(r[c] for r in ratios) for c in range(3))
    measured["white"] = (1.0, 1.0, 1.0)

    # Glare g adds the same light everywhere: seen = (1 - g) * ink + g.
    names = [n for n in INKS if n != "white"]
    num = sum((measured[n][c] - data[n][c]) * (1 - data[n][c]) for n in names for c in range(3))
    glare = num / sum((1 - data[n][c]) ** 2 for n in names for c in range(3))
    print(f"glare that best explains the photo from the datasheet: {100 * glare:.1f} % of the paper light")

    print("ink     photo look       photo/paper sRGB  datasheet/paper  distance  with glare  datasheet linear")
    for name in INKS:
        look = tuple(to_srgb(a * b) for a, b in zip(measured[name], paper))
        hazy = tuple((1 - glare) * v + glare for v in data[name])
        print(
            f"{name:7} {look!s:16} {tuple(map(to_srgb, measured[name]))!s:17} {tuple(map(to_srgb, data[name]))!s:16}"
            f" {distance(measured[name], data[name]):.3f}     {distance(measured[name], hazy):.3f}       "
            + ", ".join(f"{v:.3f}" for v in data[name])
        )
    for label, inks in [("photo", measured), ("datasheet", data)]:
        print(f"red to orange distance, {label}: {distance(inks['red'], inks['orange']):.3f}")

    if len(sys.argv) > 1:
        box = (LEFT, TOP, LEFT + VIEW[0] * SCALE, TOP + VIEW[1] * SCALE)
        view = photo.crop(tuple(int(v) for v in box)).resize(VIEW, Image.LANCZOS)
        draw = ImageDraw.Draw(view)
        for i, (x, y) in enumerate(PAPER):
            colour = (0, 200, 255) if i in keep else (255, 0, 0)
            draw.ellipse((x - 5, y - 5, x + 5, y + 5), outline=colour, width=2)
        for points in INKS.values():
            for x, y in points:
                draw.rectangle((x - 6, y - 6, x + 6, y + 6), outline=(255, 0, 255), width=2)
        view.save(sys.argv[1])


main()
