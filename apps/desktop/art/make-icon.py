"""Builds the app icon and the logo from the painted half-wood, half-lacquer mask.

  python3 art/make-icon.py art/templates/icon.webp <output folder>

icon.png    1024 px with the margins macOS expects, input for `pnpm tauri icon`
logo.webp   the mask alone, for the app's own corner
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage as nd

SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
S = 2048


def cut(path):
    """The mask without its white paper, keeping white parts inside the mask."""
    im = Image.open(path).convert("RGB")
    a = np.asarray(im, float) / 255
    label, _ = nd.label(a.min(axis=2) > 0.93)
    paper = label == label[2, 2]
    face = nd.binary_fill_holes(nd.binary_opening(~paper, iterations=3))
    alpha = nd.gaussian_filter(nd.binary_erosion(face, iterations=3).astype(float), 1.1)
    im.putalpha(Image.fromarray((alpha * 255).astype(np.uint8)))
    ys, xs = np.where(alpha > 0.02)
    return im.crop((xs.min(), ys.min(), xs.max() + 1, ys.max() + 1))


def tile():
    """Deep ink with a warm glow behind the mask, in a rounded square."""
    y, x = np.mgrid[0:S, 0:S] / S
    d = np.clip(1 - np.hypot(x - 0.5, y - 0.46) / 0.62, 0, 1)[..., None] ** 1.5
    base = np.array([13, 17, 30]) * (1 - d) + np.array([58, 70, 104]) * d
    im = Image.fromarray(base.astype(np.uint8)).convert("RGBA")
    edge = round(S * 100 / 1024)
    shape = Image.new("L", (S, S), 0)
    ImageDraw.Draw(shape).rounded_rectangle((edge, edge, S - edge, S - edge), round(S * 186 / 1024), fill=255)
    im.putalpha(shape)
    # A thin light edge, so the tile does not sink into a dark dock or taskbar.
    rim = Image.new("RGBA", (S, S), (255, 255, 255, 0))
    ImageDraw.Draw(rim).rounded_rectangle((edge + 3, edge + 3, S - edge - 3, S - edge - 3), round(S * 183 / 1024), outline=(176, 190, 226, 90), width=9)
    return Image.alpha_composite(im, rim)


mask = cut(SRC)
OUT.mkdir(parents=True, exist_ok=True)
high = round(S * 0.70)
big = mask.resize((round(high * mask.width / mask.height), high), Image.LANCZOS)
at = ((S - big.width) // 2, (S - big.height) // 2)
icon = tile()
shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
shadow.paste((0, 0, 0, 150), (at[0], at[1] + round(S * 0.016)), big.getchannel("A"))
icon = Image.alpha_composite(icon, Image.composite(shadow.filter(ImageFilter.GaussianBlur(S * 0.016)), Image.new("RGBA", (S, S)), icon.getchannel("A")))
icon.alpha_composite(big, at)
icon.resize((1024, 1024), Image.LANCZOS).save(OUT / "icon.png")
mask.resize((round(160 * mask.width / mask.height), 160), Image.LANCZOS).save(OUT / "logo.webp", quality=92, method=6)
