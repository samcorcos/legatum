#!/usr/bin/env python3
"""Take the white background out of a finished landmark cutout: gaps between leaves and wires, and the pale rim.

    python3 tools/art/fetch-sources.py docs/design/unlock-art/masters/building-grandcanal.png
    python3 tools/art/white-unmix.py building-grandcanal

Some wonders were painted on white, and the key kept white wherever leaves or guy wires enclosed it. This treats each
pale pixel near the silhouette as a mix of that white and the paint beside it, and turns the white share into
transparency. Nothing is repainted. It reads the archived master and rewrites `landmarks/<slug>-256.png` and
`unlocks/<slug>-{256,128,64}.png`. The map copy comes from the master alone, so a rerun leaves it unchanged. The card is
corrected from the existing `unlocks/<slug>-256.png`, which must be the uncorrected one. The committed cards are already
corrected, so before a rerun restore the old card: `git checkout 587ab3558 -- app/src/assets/unlocks/<slug>-256.png`.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "app/src/assets"
WHITE = np.array([218.0, 217.0, 213.0])  # the white background after the map grade
STEEL = (80, 74, 67)  # the darkest paint in the masts: a lighter one makes them vanish on grass
# Outlines on the 1254 px master where white may be enclosed: tree crowns, and masts with their guy wires. Outside
# them only the rim, and pure white just past an outline, is cleaned, so pale stone, roofs and windows stay as painted.
CROWNS = {
    "building-bletchleypark": [
        [(675, 145), (920, 145), (920, 310), (868, 350), (805, 328), (778, 325), (768, 262), (735, 262), (733, 310),
         (695, 285), (690, 240), (675, 240)],
        [(985, 325), (1190, 325), (1190, 520), (1010, 520)],
        [(60, 490), (215, 490), (205, 660), (60, 660)],
        [(400, 255), (520, 255), (520, 320), (480, 330), (400, 300)],
    ],
    "building-grandcanal": [
        [(425, 145), (580, 145), (580, 228), (550, 262), (548, 275), (430, 277)],
        [(645, 185), (765, 185), (765, 250), (752, 256), (715, 235), (695, 215), (680, 232), (645, 250)],
        [(768, 195), (895, 195), (895, 328), (790, 318), (768, 285)],
        [(135, 290), (290, 290), (290, 365), (245, 425), (135, 425)],
        [(100, 395), (205, 395), (205, 480), (150, 490), (100, 490)],
        [(955, 305), (1050, 305), (1050, 405), (1000, 405), (965, 375)],
        [(1085, 410), (1170, 410), (1170, 490), (1110, 490)],
        [(55, 500), (200, 500), (200, 560), (55, 620)],
    ],
}
MASTS = {
    "building-bletchleypark": [
        [(585, 130), (665, 130), (668, 245), (658, 280), (585, 244)],
        [(940, 235), (975, 235), (1003, 395), (984, 415), (981, 402), (959, 376), (920, 376), (910, 366)],
        [(240, 320), (256, 320), (254, 395), (240, 400)],
    ],
}


def blur(a, r):
    """A soft average over about r pixels each way (two box passes; Pillow's blur is 8-bit only)."""
    for axis in (0, 1, 0, 1):
        pad = [(r + 1, r) if i == axis else (0, 0) for i in (0, 1)]
        c = np.cumsum(np.pad(a, pad), axis=axis)
        n = a.shape[axis]
        a = (np.take(c, range(2 * r + 1, n + 2 * r + 1), axis) - np.take(c, range(n), axis)) / (2 * r + 1)
    return a


def unmix(im, slug):
    px = np.asarray(im.convert("RGBA")).astype(float)
    rgb, alpha = px[..., :3], px[..., 3]
    h, w = alpha.shape

    def mask(outlines):
        m = Image.new("1", (w, h))
        for points in outlines:
            ImageDraw.Draw(m).polygon(points, fill=1)
        return np.asarray(m)

    solid = Image.fromarray(np.where(alpha > 20, 255, 0).astype("uint8"))
    rim = np.asarray(solid.filter(ImageFilter.MinFilter(9))) == 0
    _, top, _, bottom = solid.getbbox()
    rim[round(top + 0.6 * (bottom - top)):] = False  # the ground there is already faded into the hex
    chroma = rgb.max(-1) - rgb.min(-1)
    pale = (rgb.min(-1) > 165) & (chroma < 34)
    near = np.asarray(Image.fromarray((pale * 255).astype("uint8")).filter(ImageFilter.MaxFilter(9))) > 0
    # The paint beside each pixel: a local average of what is neither pale nor on the rim.
    clean = ((alpha > 200) & ~near & ~rim).astype(float)
    weight = sum(blur(clean, r) * k for r, k in ((4, 1), (12, 1e-2), (40, 1e-4)))
    paint = np.stack([sum(blur(clean * rgb[..., c], r) * k for r, k in ((4, 1), (12, 1e-2), (40, 1e-4)))
                      for c in range(3)], -1) / np.maximum(weight, 1e-9)[..., None]
    masts = mask(MASTS.get(slug, []))
    paint[masts & (chroma < 40)] = STEEL  # the paint is the thin steel itself, not whatever is nearest
    span = WHITE - paint
    size = (span ** 2).sum(-1)
    share = ((WHITE - rgb) * span).sum(-1) / np.maximum(size, 1)
    # Sunlit leaves are paler than their neighbours but not white: from 70% paint up, a pixel stays solid.
    cover = np.clip((share - 0.06) / 0.64, 0, 1)
    # Slivers of pure white just past an outline, against a roof ridge.
    grown = Image.fromarray(((masts | mask(CROWNS[slug])) * 255).astype("uint8")).filter(ImageFilter.MaxFilter(51))
    pure = Image.fromarray((((rgb.min(-1) > 195) & (chroma < 16)) * 255).astype("uint8")).filter(ImageFilter.MaxFilter(5))
    slivers = (np.asarray(grown) > 0) & (np.asarray(pure) > 0)
    where = (rim | slivers | masts | (mask(CROWNS[slug]) & near)) & (size > 60 ** 2)
    cover = np.where(where, cover, 1)
    # Take the white out of what stays; where little paint is left to go on, use the paint beside it.
    s = np.clip(share, 0.5, 1)[..., None]
    freed = np.where(share[..., None] > 0.5, np.clip((rgb - (1 - s) * WHITE) / s, 0, 255), paint)
    out = np.where((where & (cover < 1))[..., None], freed, rgb)
    return Image.fromarray(np.dstack([out, alpha * cover]).round().astype("uint8"), "RGBA")


def small(im, size):
    """Downscale with premultiplied colour, so clear pixels never tint the edge."""
    return im.convert("RGBa").resize((size, size), Image.LANCZOS).convert("RGBA")


def main(slug):
    master = Image.open(ROOT / f"docs/design/unlock-art/masters/{slug}.png").convert("RGBA")
    fixed = unmix(master, slug)
    old, new = (np.asarray(small(m, 256)).astype(float) for m in (master, fixed))
    card_path = ASSETS / f"unlocks/{slug}-256.png"
    card = np.asarray(Image.open(card_path).convert("RGBA")).astype(float)
    # The card has its own brighter grade: learn it from the pixels both share, then apply it to the corrected ones.
    both = (old[..., 3] > 250) & (card[..., 3] > 250)
    grade, *_ = np.linalg.lstsq(np.c_[old[both][:, :3], np.ones(both.sum())], card[both][:, :3], rcond=None)
    keep = np.clip(new[..., 3] / np.maximum(old[..., 3], 1), 0, 1)
    changed = np.abs(new - old).max(-1) > 2
    graded = np.c_[new[..., :3].reshape(-1, 3), np.ones(256 * 256)] @ grade
    card[changed, :3] = np.clip(graded.reshape(256, 256, 3), 0, 255)[changed]
    card[..., 3] *= keep
    card = Image.fromarray(card.round().astype("uint8"), "RGBA")
    small(fixed, 256).save(ASSETS / f"landmarks/{slug}-256.png", optimize=True)
    card.save(card_path, optimize=True)
    for size in (128, 64):
        small(card, size).save(ASSETS / f"unlocks/{slug}-{size}.png", optimize=True)
    return fixed


if __name__ == "__main__":
    for name in sys.argv[1:]:
        main(name)
