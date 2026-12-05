#!/usr/bin/env python3
"""Paint the tileable aerial "managed forest" ground for Lumber Mills (app/public/terrain/ground/improvements/lumber-mill-512.png).

A patchwork of forest stands seen from above, the way a worked woodland looks from a plane: mature blocks,
mid-age stands, regular rows of young saplings and fresh clear-cuts with stumps and log piles, divided by
pale logging roads. Matches the farm ground's muted watercolour palette. Seamless on both axes.
Usage: python3 -I tools/art/managed_forest_texture.py OUT.png [--seed N] [--size 512]
"""
import argparse
import math
import numpy as np
from PIL import Image, ImageFilter

ap = argparse.ArgumentParser()
ap.add_argument('out')
ap.add_argument('--seed', type=int, default=7)
ap.add_argument('--size', type=int, default=512)
a = ap.parse_args()
N = a.size
SS = 2  # supersample
M = N * SS
rng = np.random.default_rng(a.seed)

def hexc(h):
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], dtype=np.float32)

PAPER = hexc('#d9cfb4')
ROAD = hexc('#d8c9a4')
ROAD_EDGE = hexc('#a99a74')
KINDS = {
    # name: ground colour, crown colour, crown radius (px at 512), density
    'mature': (hexc('#6f6b48'), hexc('#7b774f'), 6.5, 1.0),
    'middle': (hexc('#9a9266'), hexc('#8f8b5b'), 4.5, 1.0),
    'young': (hexc('#b7ab84'), hexc('#8e9160'), 2.4, 0.0),
    'cut': (hexc('#b5a37b'), None, 0, 0),
}
ORDER = ['mature'] * 4 + ['middle'] * 3 + ['young'] * 2 + ['cut']

yy, xx = np.mgrid[0:M, 0:M].astype(np.float32)

# Parcels: toroidal Voronoi of jittered grid points (stands are blocky, roughly 90-150 px across).
G = 6
pts = []
for gy in range(G):
    for gx in range(G):
        if rng.random() < 0.18: continue  # a missing seed merges two blocks into one larger stand
        pts.append(((gx + 0.05 + 0.9 * rng.random()) / G * M, (gy + 0.05 + 0.9 * rng.random()) / G * M))
pts = np.array(pts, dtype=np.float32)
# Anisotropic metric so the blocks look surveyed (straighter edges) rather than cellular.
d1 = np.full((M, M), 1e9, np.float32); d2 = np.full((M, M), 1e9, np.float32); lab = np.zeros((M, M), np.int32); lab2 = np.zeros((M, M), np.int32)
for k, (px, py) in enumerate(pts):
    dx = np.abs(xx - px); dx = np.minimum(dx, M - dx)
    dy = np.abs(yy - py); dy = np.minimum(dy, M - dy)
    d = np.maximum(dx * 0.92, dy) * 0.6 + np.hypot(dx, dy) * 0.4
    closer = d < d1
    second = (~closer) & (d < d2)
    lab2 = np.where(closer, lab, np.where(second, k, lab2))
    d2 = np.where(closer, d1, np.minimum(d2, d))
    lab = np.where(closer, k, lab)
    d1 = np.where(closer, d, d1)
edge = d2 - d1  # distance to the parcel border

kinds = [ORDER[rng.integers(len(ORDER))] for _ in pts]
# Keep the crowns in the map forest's warm olive and ochre, not cool greens: under a territory tint cool greens turn grey.
# Every tile carries the whole story at least once: a fresh cut and a young planting.
kinds[0], kinds[len(kinds) // 2] = 'cut', 'young'
img = np.zeros((M, M, 3), np.float32)
for k, kind in enumerate(kinds):
    img[lab == k] = KINDS[kind][0]

def wrap_disc(canvas, cx, cy, r, col, light):
    """Soft crown seen from above: shaded on the lower right, lit upper left, with a faint cast shadow. Wraps."""
    R = int(r * 1.8) + 2
    x0, y0 = int(cx) - R, int(cy) - R
    sub_y, sub_x = np.mgrid[y0:y0 + 2 * R, x0:x0 + 2 * R].astype(np.float32)
    ddx, ddy = sub_x - cx, sub_y - cy
    # shadow
    sd = np.hypot(ddx - r * 0.35, ddy - r * 0.35) / r
    sh = np.clip(1.15 - sd, 0, 1) * 0.38
    dd = np.hypot(ddx, ddy) / r
    a = np.clip((1.0 - dd) * 3.0, 0, 1)
    shade = 1.0 + light * (-(ddx + ddy) / (r * 2.2)) - 0.12 * dd
    c = col[None, None, :] * shade[..., None]
    iy = (np.arange(y0, y0 + 2 * R) % M)[:, None]
    ix = (np.arange(x0, x0 + 2 * R) % M)[None, :]
    base = canvas[iy, ix]
    base = base * (1 - sh[..., None])
    canvas[iy, ix] = base * (1 - a[..., None]) + c * a[..., None]

inside = lambda k, x, y: lab[int(y) % M, int(x) % M] == k and edge[int(y) % M, int(x) % M] > 7 * SS

for k, kind in enumerate(kinds):
    ground, crown, r, dens = KINDS[kind]
    cx, cy = pts[k]
    if kind in ('mature', 'middle'):
        rr = r * SS
        step = rr * 1.45
        cand = []
        for gy in np.arange(-M / 2, M / 2, step):
            for gx in np.arange(-M / 2, M / 2, step * 0.95):
                x = cx + gx + rng.normal(0, rr * 0.35); y = cy + gy + rng.normal(0, rr * 0.35)
                if inside(k, x, y): cand.append((y, x))
        cand.sort()
        for y, x in cand:
            tone = crown * (0.86 + 0.26 * rng.random())
            wrap_disc(img, x, y, rr * (0.75 + 0.5 * rng.random()), tone, 0.32)
    elif kind == 'young':
        ang = rng.random() * math.pi
        ux, uy = math.cos(ang), math.sin(ang)
        rr = r * SS
        spacing, along = rr * 3.2, rr * 2.6
        for j in np.arange(-M / 1.4, M / 1.4, spacing):
            for i in np.arange(-M / 1.4, M / 1.4, along):
                x = cx + ux * i - uy * j + rng.normal(0, rr * 0.12)
                y = cy + uy * i + ux * j + rng.normal(0, rr * 0.12)
                if inside(k, x, y) and rng.random() < 0.93:
                    wrap_disc(img, x, y, rr * (0.8 + 0.4 * rng.random()), crown * (0.9 + 0.2 * rng.random()), 0.25)
    else:  # clear-cut: stumps, slash and a few log piles
        n = int((lab == k).sum() / (M * M) * 2600)
        # skid trails: a few curving tracks fanning out from the road
        for _ in range(3):
            t0 = rng.random() * math.tau; x, y = cx, cy
            for st in range(60):
                t0 += rng.normal(0, 0.12); x += math.cos(t0) * SS * 1.5; y += math.sin(t0) * SS * 1.5
                if not inside(k, x, y): break
                wrap_disc(img, x, y, SS * 1.6, hexc('#a8946e'), 0.0)
        for _ in range(n):
            x, y = cx + rng.normal(0, M * 0.12), cy + rng.normal(0, M * 0.12)
            if not inside(k, x, y): continue
            u = rng.random()
            if u < 0.55:
                wrap_disc(img, x, y, SS * 1.2, hexc('#7f6d52'), 0.4)
            elif u < 0.7:
                wrap_disc(img, x, y, SS * (2 + 2 * rng.random()), hexc('#9c9a6c'), 0.2)  # regrowth tuft
            else:
                # slash: short dark twigs
                L = SS * (3 + 4 * rng.random()); t = rng.random() * math.pi
                for s in np.linspace(0, 1, int(L)):
                    px, py = int(x + math.cos(t) * L * s) % M, int(y + math.sin(t) * L * s) % M
                    img[py, px] = img[py, px] * 0.82
        for _ in range(2):
            x, y = cx + rng.normal(0, M * 0.05), cy + rng.normal(0, M * 0.05)
            if not inside(k, x, y): continue
            t = rng.random() * math.pi
            for row in range(3):
                for s in np.linspace(-1, 1, 9):
                    px = x + math.cos(t) * s * SS * 7 - math.sin(t) * row * SS * 1.8
                    py = y + math.sin(t) * s * SS * 7 + math.cos(t) * row * SS * 1.8
                    wrap_disc(img, px, py, SS * 1.0, hexc('#9a7f5a'), 0.3)

# Logging roads on parcel borders: pale dirt with darker verges.
# Only some stand borders carry a road; the rest are a soft change of stand.
pair_road = {}
keyed = np.minimum(lab, lab2) * 1000 + np.maximum(lab, lab2)
roadmask = np.zeros((M, M), bool)
for key in np.unique(keyed):
    if rng.random() < 0.6: roadmask |= keyed == key
road = np.clip((3.6 * SS - edge) / (1.5 * SS), 0, 1) * roadmask
verge = (np.clip((6.0 * SS - edge) / (1.5 * SS), 0, 1) * roadmask) - road
img = img * (1 - verge[..., None] * 0.45) + ROAD_EDGE * (verge[..., None] * 0.45)
img = img * (1 - road[..., None]) + ROAD * road[..., None]

# Watercolour: low-frequency wash + paper grain, then a gentle pull toward the paper tone.
def tile_noise(scale, octaves=3):
    out = np.zeros((M, M), np.float32)
    for o in range(octaves):
        f = scale * (2 ** o)
        g = rng.random((f, f)).astype(np.float32)
        im = Image.fromarray((g * 255).astype(np.uint8)).resize((M, M), Image.BICUBIC)
        # wrap: blend with a shifted copy so edges match
        arr = np.asarray(im, np.float32) / 255
        out += arr / (2 ** o)
    return out / out.max()
wash = tile_noise(4)
wash = (wash + np.roll(wash, M // 2, 0) + np.roll(wash, M // 2, 1) + np.roll(np.roll(wash, M // 2, 0), M // 2, 1)) / 4
img = img * (0.9 + 0.2 * wash[..., None])
grain = rng.normal(0, 4.0, (M, M, 1)).astype(np.float32)
img = img + grain
img = img * 0.9 + PAPER * 0.1
img = np.clip(img, 0, 255).astype(np.uint8)
out = Image.fromarray(img).filter(ImageFilter.GaussianBlur(0.6 * SS)).resize((N, N), Image.LANCZOS)
out.save(a.out)
print('wrote', a.out)
