#!/usr/bin/env python3
"""Measure the 3D Tank beside its painting: size on screen, and light against dark.

    python3 tools/art/tabletop/tank/measure.py                 the pack in this checkout
    python3 tools/art/tabletop/tank/measure.py --pack DIR      another one, such as the Tank before it was rebuilt

These are estimates, not readings of the running game. The vehicle is drawn here without its stone, ground or neighbours, with
parallel lines instead of the game's perspective, in the sums of `lit` and `shown` in crates/render/src/board/light.wgsl as they were
before #3538, which made the sky brighter on the sun's side. Adding that raised this Tank's contrast by 0.2 to 1.2 in the nine
rows "on the map". The shadow is a plain picture of the one that the far copy casts on either copy, as in the game. Contrast is the
brightness (0.2126 R + 0.7152 G + 0.0722 B of the screen's 0 to 255) at the 95th percentile less that at the 5th. The rows "on the
map" have the map's own few pixels, which blur light into dark. They change a little with where the piece falls on the pixels, so the
last column gives the lowest contrast over every such place. Needs NumPy and Pillow; takes under a minute.
"""
import argparse
import json
import math
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4]
UNITS = ROOT / "app/src/assets/units"
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("x", "u1", 4)])
SUN = np.array([-0.7305, 0.3903, 0.5604])
# Camera: degrees turned from the south, and degrees above the table. The painting's, fitted from its base, and the game's own.
VIEWS = {"painting's angle": (-11, 11), "normal view": (0, 50)}
TURNED = {"turned 30 left": (30, 50), "turned 30 right": (-30, 50)}  # as the map shows it after a turn of the camera
SIZE, SCALE, HIGH = (600, 520), 11, 9
# The 2D map: a piece's half-width stops at 18 px (`token_half`), and its picture's side is this many times that (`mini_side`).
SIDE = 18 * 2.8 * 1.2
OPAQUE = 128


def load(pack, copy):
    """One copy of the vehicle as it stands in the game, without what hangs on the stone's bone."""
    listed = json.loads((pack / "manifest.json").read_text())
    level = next(iter(listed["models"].values()))["levels"][copy]
    (c, cs), (i, n) = level["corners"], level["indices"]
    v = np.fromfile(pack / "mesh.v", CORNER)[c:c + cs]
    own = np.fromfile(pack / "skin.v", "u1").reshape(-1, 8)[c:c + cs, 0] == 1
    f = np.fromfile(pack / "mesh.i", "<u2")[i:i + n].reshape(-1, 3).astype(int)
    a = listed["base"]["rest"]
    turn = np.array([[math.cos(a), -math.sin(a), 0], [math.sin(a), math.cos(a), 0], [0, 0, 1]])
    paint = np.asarray(Image.open(pack / "paint.webp").convert("RGB")) / 255
    return v["p"] @ turn.T, v["n"][:, :3] / 127 @ turn.T, v, f[own[f].all(1)], own, paint ** 2.2


def whole(at, faces, w, h, spare):
    """Fails if any of the vehicle would fall outside the picture, or within `spare` pixels of its edge."""
    x, y = at[faces][..., 0], at[faces][..., 1]
    assert min(x.min(), y.min(), w - x.max(), h - y.max()) >= spare, "the vehicle does not fit in the picture"


def camera(turn, lean):
    a, e = math.radians(turn), math.radians(lean)
    to = np.array([math.sin(a) * math.cos(e), math.cos(a) * math.cos(e), math.sin(e)])
    right = np.array([math.cos(a), -math.sin(a), 0])
    return right, np.cross(right, to), to


def raster(at, faces, w, h, front):
    """The nearest face in each pixel, and where in it."""
    deep, face, part = np.full((h, w), -1e9), np.full((h, w), -1), np.zeros((h, w, 2))
    p = at[faces]
    b, c = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]
    area = b[:, 0] * c[:, 1] - c[:, 0] * b[:, 1]
    for k in np.flatnonzero(area < -1e-9 if front else np.abs(area) > 1e-9):
        x0, y0 = np.maximum((p[k, :, :2].min(0) - 0.5).astype(int), 0)
        x1, y1 = np.minimum((p[k, :, :2].max(0) + 1.5).astype(int), (w, h))
        if x0 >= x1 or y0 >= y1:
            continue
        x, y = np.arange(x0, x1) + 0.5 - p[k, 0, 0], (np.arange(y0, y1) + 0.5 - p[k, 0, 1])[:, None]
        s, t = (x * c[k, 1] - c[k, 0] * y) / area[k], (b[k, 0] * y - x * b[k, 1]) / area[k]
        z = p[k, 0, 2] + s * b[k, 2] + t * c[k, 2]
        here = np.s_[y0:y1, x0:x1]
        ok = (s >= 0) & (t >= 0) & (s + t <= 1) & (z > deep[here])
        deep[here][ok], face[here][ok], part[here][ok] = z[ok], k, np.stack([s, t], -1)[ok]
    return deep, face, part


def shown(c):
    """Khronos PBR Neutral and the screen's curve, as in light.wgsl."""
    low = c.min(-1, keepdims=True)
    c = np.maximum(c - np.where(low < 0.08, low - 6.25 * low ** 2, 0.04), 0)
    peak = c.max(-1, keepdims=True)
    top = 1 - 0.0576 / np.maximum(peak - 0.52, 0.24)
    c = np.where(peak > 0.76, top + (c * top / np.maximum(peak, 1e-6) - top) / (0.15 * (peak - top) + 1), c)
    return np.where(c > 0.0031308, 1.055 * np.maximum(c, 1e-4) ** (1 / 2.4) - 0.055, 12.92 * c)


def brightness(pack, copy, view, zoom=None):
    """How bright each pixel of the vehicle is, once. With `zoom`, as many pixels as the map gives it at screen density 1: drawn
    finely over the stone's grey, then averaged, once for each place it can take on the map's pixels, the middle one first."""
    fine = round(12 / zoom) if zoom else 1
    scale = zoom * fine if zoom else SCALE
    p, n, v, f, _, paint = load(pack, copy)
    right, up, to = camera(*(VIEWS | TURNED)[view])
    w, h = SIZE
    mid = p - [0, 0, HIGH]
    seen = np.stack([mid @ right * scale + w / 2, h / 2 - mid @ up * scale, mid @ to], -1)
    whole(seen, f, w, h, 2 * fine)
    _, face, part = raster(seen, f, w, h, True)
    sx = np.cross(SUN, [0, 0, 1])
    sx /= np.linalg.norm(sx)
    sy = np.cross(SUN, sx)
    # The game casts a piece's shadow with its next coarser copy (`sun[0].add` in crates/render/src/board.rs).
    q, _, _, g, *_ = load(pack, 1)
    cast = np.stack([q @ sx * 9 + 320, q @ sy * 9 + 320, q @ SUN], -1)
    whole(cast, g, 640, 640, 2)
    sun = raster(cast, g, 640, 640, False)[0]
    own, part = f[face[face >= 0]], part[face >= 0]
    share = np.column_stack([1 - part.sum(1), part])

    def blend(x):
        return np.einsum("ij,ijk->ik", share, x.reshape(len(x), -1)[own])
    at, out = blend(p), blend(n)
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    free, gloss = blend(v["n"][:, 3] / 127)[:, 0], blend(v["x"][:, 1] / 255)[:, 0]
    q = np.clip(blend(v["uv"] / 65535) * paint.shape[1::-1] - 0.5, 0, np.array(paint.shape[1::-1]) - 1.001)
    i, r = q.astype(int), q % 1
    base = sum(paint[i[:, 1] + b, i[:, 0] + a] * (np.abs(1 - a - r[:, 0]) * np.abs(1 - b - r[:, 1]))[:, None]
               for a in (0, 1) for b in (0, 1))
    from_ = at + out * 0.15
    x, y = (np.clip((from_ @ s * 9 + 320).astype(int), 0, 639) for s in (sx, sy))
    nl = np.maximum(out @ SUN, 0)
    on = nl * (sun[y, x] < from_ @ SUN + 0.25)
    half = (to + SUN) / np.linalg.norm(to + SUN)
    nh, nv = np.maximum(out @ half, 0), np.maximum(out @ to, 0.02)
    rough, spec = 0.86 - 0.54 * gloss, 0.03 + 0.02 * gloss
    a2, k = rough ** 4, (rough + 1) ** 2 / 8
    d = a2 / (math.pi * (nh * nh * (a2 - 1) + 1) ** 2)
    vis = 1 / (4 * (nl * (1 - k) + k) * (nv * (1 - k) + k))
    fresnel = spec + (1 - spec) * (1 - max(half @ to, 0)) ** 5
    s = np.array([1.178, 1.036, 0.848]) * on[:, None]
    up_ = (out[:, 2:] + 1) / 2
    bright = ([0.17, 0.165, 0.13] * (1 - up_) + [0.372, 0.408, 0.456] * up_) * free[:, None]
    grey = base @ [0.3, 0.6, 0.1]
    sees = np.maximum(free, ((free * (2.0404 * grey - 0.3324) - 4.7951 * grey + 0.6417) * free + 2.7552 * grey + 0.6903) * free)
    sky = ([0.56, 0.51, 0.45] * (1 - up_) + [0.39, 0.42, 0.46] * up_) * sees[:, None]
    sky += (bright - sky) * on[:, None]
    sheen = spec + (1 - spec) * 0.35 * (1 - nv) ** 5
    c = shown(base * (sky + s) + s * (math.pi * d * vis * fresnel)[:, None] + sky * (sheen * (1 - rough) * 0.8)[:, None])
    light = np.clip(c, 0, 1) * 255 @ [0.2126, 0.7152, 0.0722]
    if not zoom:
        return [light]
    picture = np.full((h, w), 95.0)
    picture[face >= 0] = light
    out = []
    for j in range(fine):
        for i in range(fine):
            a, b = (h - j) // fine, (w - i) // fine
            small, share = (x[j:j + a * fine, i:i + b * fine].reshape(a, fine, b, fine).mean((1, 3))
                            for x in (picture, (face >= 0) * 1.0))
            out.append(small[share > 0.5])
    return out


def vehicle(picture):
    """The painted vehicle's own pixels: opaque, and not the pale wooden base in the lower quarter."""
    c = np.asarray(picture.convert("RGBA")).astype(int)
    low = np.arange(len(c))[:, None] > 0.72 * len(c)
    wood = low & (c[..., 0] > 150) & (c[..., 0] - c[..., 2] > 45) & (c[..., 0] - c[..., 1] > 18)
    return c[..., :3], (c[..., 3] > OPAQUE) & ~wood


def extent(mask):
    """Width and height in pixels, leaving out rows and columns with fewer than three."""
    return [int(np.ptp(np.flatnonzero(mask.sum(k) >= 3))) + 1 for k in (0, 1)]


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("--pack", type=Path, default=ROOT / "assets/tabletop/unit-tank")
    pack = ask.parse_args().pack
    print("Size on screen, CSS px, vehicle without its base")
    _, still = vehicle(Image.open(UNITS / "tank-256.png"))
    w, h = extent(still)
    print(f"  2D still picture, both zooms       {w * SIDE / 256:.1f} x {h * SIDE / 256:.1f}   ({w} x {h} of 256 px)")
    listed = json.loads((UNITS / "anim/painterly/tank-anim.json").read_text())
    # `animatedFigureRect` in app/src/map/sprites.ts: armour stands 0.68 of the side high, but no wider than the side.
    grown = min(2.1, 0.68 / listed["bodyHeightFrac"], 1 / listed["bodyWidthFrac"])
    cell = Image.open(UNITS / "anim/painterly/tank-idle-sheet.webp").crop((0, 0, 128, 128))
    w, h = extent(np.asarray(cell.convert("RGBA"))[..., 3] > OPAQUE)
    print(f"  2D animated picture, both zooms    {w * SIDE * grown / 128:.1f} x {h * SIDE * grown / 128:.1f}   "
          f"({w} x {h} of 128 px, drawn {grown:.3f} times as large)")
    p, *_, own, _ = load(pack, 0)
    right, up, _ = camera(*VIEWS["normal view"])
    for zoom in (1.25, 2.4):
        print(f"  3D near copy at {zoom}x, normal view {np.ptp(p[own] @ right) * zoom:.1f} x {np.ptp(p[own] @ up) * zoom:.1f}")
    print("Brightness, 0 to 255:                     5th  50th  95th  contrast  of the painting's  lowest")
    c, still = vehicle(Image.open(UNITS / "tank-panel.png"))
    painted = None
    rows = [("painting, tank-panel.png", [c[still] @ [0.2126, 0.7152, 0.0722]])]
    rows += [(f"3D {('near', 'far')[k]} copy, {view}", brightness(pack, k, view)) for k in (0, 1) for view in VIEWS]
    rows += [(f"on the map at {zoom}x, {view}", brightness(pack, k, view, zoom))
             for view in ("normal view", *TURNED) for zoom, k in ((1.25, 1), (2.4, 1), (4.8, 0))]
    for name, places in rows:
        a, b, d = np.percentile(places[0], [5, 50, 95])
        painted = painted or d - a
        low = min(np.subtract(*np.percentile(x, [95, 5])) for x in places)
        print(f"  {name:38}{a:5.0f}{b:6.0f}{d:6.0f}{d - a:10.1f}{(d - a) / painted:12.2f}" + (f"{low:16.1f}" if len(places) > 1 else ""))


if __name__ == "__main__":
    main()
