"""Turns the painted templates into the two sheets the app colours at run time.

The templates use a colour key: green ground, orange pattern, black lines, white eyes. Every pixel is
split back into those parts, so any mask can be painted in any colours while its light and shade stay.

  python3 art/pack-masks.py art/templates src/assets/masks

paint.webp   red: pattern, green: lines, blue: eye white
shade.webp   red: light (128 is the plain colour), green: outline of the mask
marks.webp   red: light, green: outline of the forehead mark
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage as nd

SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
CELL = (184, 240)
COLS = 6
MARK = 72


def linear(im):
    a = np.asarray(im.convert("RGB"), dtype=float) / 255
    return a**2.2


def smooth(x, lo, hi):
    t = np.clip((x - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def outline(p):
    """How much of each pixel is the subject and not the white paper."""
    near = p.min(axis=2) > 0.80
    label, _ = nd.label(near)
    paper = label == label[2, 2]
    solid = nd.binary_erosion(~paper, iterations=3)
    inside = nd.gaussian_filter(nd.binary_erosion(~paper, iterations=2).astype(float), 1.0)
    return np.where(solid, 1, np.where(paper, 0, inside)), paper


def flat(p, where):
    return np.median(p[where], axis=0)


def split(path):
    p = linear(Image.open(path).resize((1024, 1024), Image.LANCZOS))
    alpha, paper = outline(p)
    r, g, b = p[..., 0], p[..., 1], p[..., 2]
    face = alpha > 0.99
    green = flat(p, face & (g > 2.2 * r) & (g > 0.06))
    is_orange = face & (r > 3 * g) & (r > 0.4)
    orange = flat(p, is_orange)
    white = np.array([1.0, 1.0, 1.0])
    with np.errstate(all="ignore"):  # Apple's matmul raises flags on clean input
        parts = p @ np.linalg.inv(np.stack([green, orange, white]))
    ground, pattern, pale = (np.clip(parts[..., i], 0, None) for i in range(3))
    colour = ground + pattern

    ys, xs = np.where(face)
    # Every template has its eyes in the same place. Inside them anything grey is eye white or line,
    # never a shade of the face, or the eyes would take on its colour.
    y, x = np.mgrid[0:1024, 0:1024]
    x = np.abs(x - 512)
    eyes = smooth(y, 474, 482) * (1 - smooth(y, 552, 562)) * smooth(x, 52, 64) * (1 - smooth(x, 214, 226))
    top = p.max(axis=2) ** (1 / 2.2)
    grey = 1 - smooth((top - p.min(axis=2) ** (1 / 2.2)) / (top + 0.02), 0.22, 0.42)
    bright = smooth(top, 0.18, 0.80)
    eye = eyes * grey * bright
    line = np.maximum((1 - smooth(colour + pale * 1.5, 0.10, 0.34)) * (1 - eye), eyes * grey * (1 - bright))
    share = smooth(pattern / (colour + 1e-4), 0.25, 0.75) * (1 - line) * (1 - eye)

    # Light, compared with the plain colour. Lines and eyes keep only a hint of it.
    light = colour + pale * 1.6
    light = light * (1 - line) * (1 - eye) + (line + eye)
    light = np.clip(light, 0, 2) ** (1 / 2.2)
    return np.dstack([share, line, eye]), light, alpha, (xs.min(), ys.min(), xs.max(), ys.max())


def cell(a, box, size):
    im = Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8))
    return np.asarray(im.resize(size, Image.LANCZOS, box=box))


def save(sheet, name):
    # Lossless: the three channels are unrelated, and lossy WebP would smear one into another.
    Image.fromarray(sheet & 0xF8 | sheet >> 5).save(OUT / name, lossless=True, method=6, exact=True)


OUT.mkdir(parents=True, exist_ok=True)
templates = [split(f) for f in sorted(SRC.glob("m[0-9][0-9].webp"))]
boxes = np.array([t[3] for t in templates])
x0, y0, x1, y1 = boxes[:, 0].min(), boxes[:, 1].min(), boxes[:, 2].max(), boxes[:, 3].max()
tall = (y1 - y0) * 1.02
wide = max((x1 - x0) * 1.02, tall * CELL[0] / CELL[1])
tall = wide * CELL[1] / CELL[0]
cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
box = (cx - wide / 2, cy - tall / 2, cx + wide / 2, cy + tall / 2)

lines = -(-len(templates) // COLS)
paint = np.zeros((lines * CELL[1], COLS * CELL[0], 3), np.uint8)
shade = np.zeros_like(paint)
for i, (weights, light, alpha, _) in enumerate(templates):
    at = np.s_[i // COLS * CELL[1] : (i // COLS + 1) * CELL[1], i % COLS * CELL[0] : (i % COLS + 1) * CELL[0]]
    for c in range(3):
        paint[at][..., c] = cell(weights[..., c], box, CELL)
    # Beyond the edge the light stays plain, so the outline does not pick up a dark or pale rim.
    shade[at][..., 0] = cell(np.where(alpha > 0.5, light, 1) / 2, box, CELL)
    shade[at][..., 1] = cell(alpha, box, CELL)
save(paint, "paint.webp")
save(shade, "shade.webp")

p = linear(Image.open(SRC / "marks.webp").resize((1024, 1024), Image.LANCZOS))
r, g, b = p[..., 0], p[..., 1], p[..., 2]
cover = smooth(1 - b / np.maximum(r, 1e-3), 0.25, 0.75)
light = np.clip((r + g) / np.median((r + g)[cover > 0.95]), 0, 2) ** (1 / 2.2)
marks = np.zeros((MARK, MARK * 9, 3), np.uint8)
for i in range(9):
    y, x = i // 3 * 1024 // 3, i % 3 * 1024 // 3
    part = np.s_[y : y + 341, x : x + 341]
    ys, xs = np.where(cover[part] > 0.5)
    half = max(np.ptp(ys), np.ptp(xs)) / 2 * 1.06
    my, mx = (ys.min() + ys.max()) / 2 + y, (xs.min() + xs.max()) / 2 + x
    at = (mx - half, my - half, mx + half, my + half)
    marks[:, i * MARK : (i + 1) * MARK, 0] = cell(np.where(cover > 0.5, light, 1) / 2, at, (MARK, MARK))
    marks[:, i * MARK : (i + 1) * MARK, 1] = cell(cover, at, (MARK, MARK))
save(marks, "marks.webp")
print(f"{len(templates)} masks, box {[round(v) for v in box]}, " + ", ".join(f"{f.name} {f.stat().st_size // 1024} KB" for f in sorted(OUT.glob('*.webp'))))
