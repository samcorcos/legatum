#!/usr/bin/env python3
"""Build the 3D map's Panzer: `assets/tabletop/unit-panzer/`.

    python3 tools/art/tabletop/units/panzer.py            write the pack
    python3 tools/art/tabletop/units/panzer.py --check    rebuild it in memory and compare
    python3 tools/art/tabletop/units/panzer.py --out DIR  write it somewhere else

Needs NumPy and Pillow only. The shapes, tracks, light and packing come from the Tank's script (`../tank/build.py`); this file
has the Panzer's own parts, in numbers fitted by eye to its painting, and its paint. No picture is read but the stone's.
The stone's mesh and picture are the Tank's (`../tank/kept/`). The poses, clips and base settings are those of the first Panzer,
read from Git at a fixed commit.

Map units: x to the vehicle's left, y ahead, z up from the top of the stone. The big plates lie on `CHARTS`, flat pictures
seen along an axis. Each pixel there knows its place on the vehicle, so the camouflage runs on from plate to plate, edges wear
where the shape turns, and corners darken.
"""
import argparse
import hashlib
import io
import json
import math
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tank"))
import build as T  # noqa: E402
from measure import raster  # noqa: E402

SOURCE = "7450f6e19f3f2c27316f774be2e4493509fe028f"
ROOT = Path(__file__).resolve().parents[4]
NAME = "assets/tabletop/unit-panzer"
FAR, NEAR = T.FAR, T.NEAR

# The running gear, as the Tank's `track` reads it.
WHEEL_R = 1.46
# In pairs, and clear of the idler and of the drive wheel's teeth.
WHEELS = tuple(-11.65 + 3.15 * k - 0.1 * (k % 2) for k in range(8))
T.WHEELS, T.WHEEL_R, T.WHEEL_Z = WHEELS, WHEEL_R, WHEEL_R + 0.75
T.IDLER_AT, T.IDLER_R, T.SPROCKET_AT, T.SPROCKET_R = (-14.6, 5.1), 2.45, (14.2, 5.0), 2.75
T.TRACK_X = (5.3, 8.7)

# Where each picture lies on the sheet: left, top, width, height. The stone has 512..768 by 0..256, PLAIN what is below it.
T.TREAD, T.SIDE, T.INNER = (4, 400, 128, 48), (4, 456, 128, 14), (4, 474, 128, 14)
T.WHEEL, T.SPROCKET, T.IDLER = (428, 254, 80, 80), (428, 342, 80, 80), (428, 430, 78, 78)
T.RUBBER, T.DARK, T.GLASS, T.GRIME = (140, 448, 52, 52), (200, 448, 24, 24), (232, 448, 24, 24), (308, 402, 112, 106)
BARREL = (140, 400, 160, 40)
# Flat pictures: the sheet's box, what runs right and down on it, the axis it is seen along, and its reach right and down.
X, Y, Z = np.eye(3)
CHARTS = {
    "deck": ((4, 4, 152, 264), X, -Y, Z, (-9.6, 9.6), (-18.2, 17.2)),
    "skirt": ((164, 4, 328, 72), Y, -Z, X, (-14.2, 13.4), (-10.2, -4.1)),
    "side": ((164, 130, 312, 48), Y, -Z, X, (-17.2, 9), (-12.8, -8.7)),
    "front": ((4, 276, 180, 116), X, -Z, Y, (-9.2, 9.2), (-12.8, -1.5)),
    "rear": ((192, 254, 112, 84), X, -Z, -Y, (-8.4, 8.4), (-12.4, -1.5)),
    "roof": ((312, 254, 108, 140), X, -Y, Z, (-5.4, 5.4), (-6.4, 7.0)),
    "cheek": ((164, 186, 144, 60), Y, -Z, X, (-6.8, 6.4), (-17.4, -12.3)),
    "face": ((316, 186, 124, 60), X, -Z, Y, (-5.4, 5.4), (-17.4, -12.3)),
}
WRAP = (164, 84, 344, 38)  # the plates round the turret, unrolled


# ---------------------------------------------------------------- shapes

def on(chart, p):
    (x, y, w, h), right, down, _, (a0, a1), (b0, b1) = CHARTS[chart]
    a, b = p @ right, p @ down
    if chart in ("skirt", "side", "cheek"):
        a = p[..., 1]
    return np.stack([x + 2 + (a - a0) / (a1 - a0) * (w - 4), y + 2 + (b - b0) / (b1 - b0) * (h - 4)], -1)


def dress(solid, top, side, front, rear):
    """Lay each face on the picture that looks at it."""
    out = T.Solid()
    for p, _, n, g in zip(solid.p, solid.uv, solid.n, solid.gloss):
        flat = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
        flat /= np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-9)
        for k in range(len(p)):
            a = np.abs(flat[k])
            name = top if flat[k, 2] > 0.5 else side if a[0] >= a[1] else front if flat[k, 1] > 0 else rear
            out.add(p[k:k + 1], on(name, p[k:k + 1]), n[k:k + 1], g[0])
    return out


def hull_paint(solid):
    return dress(solid, "deck", "side", "front", "rear")


def turret_paint(solid):
    return dress(solid, "roof", "cheek", "face", "face")


def loft(foot, top, foot_z, top_z, crease=25):
    """Straight walls from one flat outline, given the usual way round, up to another, and a lid."""
    foot, top = np.array(foot, float), np.array(top, float)
    n = len(foot)
    v = np.concatenate([np.column_stack([foot, np.broadcast_to(foot_z, n)]), np.column_stack([top, np.broadcast_to(top_z, n)])])
    s = T.Solid()
    s.mesh(v, [f for i in range(n) for f in ((i, (i + 1) % n, n + (i + 1) % n), (i, n + (i + 1) % n, n + i))]
           + [(n, n + i, n + i + 1) for i in range(1, n - 1)], T.patch(v), crease)
    return s


def slab(outline, x, thick, lean=0.0):
    """A flat plate standing along the vehicle's left side: `outline` in y and z, counted the usual way round from outside."""
    q = np.array(outline, float)
    n = len(q)
    out = x + lean * (q[:, 1] - 9.8) / -5.5
    v = np.concatenate([np.column_stack([out, q]), np.column_stack([out - thick, q])])
    s = T.Solid()
    fan = [(0, i, i + 1) for i in range(1, n - 1)]
    s.mesh(v, fan + [(n + a, n + c, n + b) for a, b, c in fan]
           + [f for i in range(n) for f in ((i, n + i, n + (i + 1) % n), (i, n + (i + 1) % n, (i + 1) % n))], on("skirt", v), 25)
    return s


def sheet(rows, thick, x0, x1):
    """A long guard: `rows` of y and z, bent down at its outer edge."""
    v = np.array([[(x0, y, z), (x1 - 0.15, y, z), (x1, y, z - 0.12), (x1, y, z - thick), (x0, y, z - thick)] for y, z in rows]).reshape(-1, 3)
    s = T.Solid()
    n = len(rows)
    ends = [f for a in (0, (n - 1) * 5) for f in ((a, a + 1, a + 2), (a, a + 2, a + 3), (a, a + 3, a + 4))]
    ends = [f[::-1] if f[0] == 0 else f for f in ends]
    s.mesh(v, np.concatenate([T.grid(n, 5), ends]), T.patch(v), 40)
    return s


def bar(size, at, shift=0, box=T.PLAIN):
    return moved(T.block(size, box=box, shift=shift, fine=NEAR), at)


def moved(solid, at, turn=np.eye(3)):
    s = T.Solid()
    s.take(solid, turn, at)
    return s


SKIRT_X = 9.5
PLATES = np.linspace(-14.0, 13.0, 7)


def running(fine):
    s = T.track(fine)
    sides = (8, 10)[fine]
    r = WHEEL_R
    dish = [(r, -2.2), (r, 0), (0.72 * r, -0.24), (0.3 * r, 0.28), (0, 0.36)]
    dish = dish if fine else [(r, -1.6), (r, 0), (0.3 * r, 0.1), (0, 0.2)]
    for k, y in enumerate(WHEELS):
        s.take(T.lathe(dish, sides, uv=T.disc(T.WHEEL, r, k * 1.3), crease=60, turn=math.pi / sides), T.OUT, (8.55, y, T.WHEEL_Z))
    r = T.IDLER_R
    s.take(T.lathe([(0, -2.4), (r, -2.4), (r, 0), (0.8 * r, 0.1), (0.72 * r, -0.2), (0.2 * r, 0.1), (0, 0.3)][:: 1 if fine else 2], (9, 12)[fine],
                   uv=T.disc(T.IDLER, r), crease=60), T.OUT, (8.4, *T.IDLER_AT))
    r = T.SPROCKET_R
    s.take(T.lathe([(r - 0.3, -2.6), (r - 0.3, 0)], (8, 12)[fine], uv=T.disc(T.RUBBER, 4)), T.OUT, (8.3, *T.SPROCKET_AT))
    s.take(T.gear(14, 2.45, 3.1, 0.3, fine), T.OUT, (8.45, *T.SPROCKET_AT))
    if fine:
        s.take(T.lathe([(1.15, 0), (0.95, 0.4), (0.4, 0.5), (0, 0.62)], 10, uv=T.disc(T.SPROCKET, 3.1), crease=60), T.OUT, (8.75, *T.SPROCKET_AT))
    return s


def flank(fine):
    """What hangs on the left side: the guard over the track, and the side plates on their rail."""
    s = T.Solid()
    s.take(hull_paint(sheet([(-17.4, 8.2), (-16.4, 9.05), (12.2, 9.05), (15.0, 8.75), (17.0, 7.9), (18.0, 6.7)], 0.32, 4.9, 9.2)))
    for k, (a, b) in enumerate(zip(PLATES, PLATES[1:])):
        foot, top = 4.35 + 0.16 * (k % 2), 9.85
        plate = [(a + 0.04, foot), (b - 0.04, foot), (b - 0.04, top), (a + 0.04, top)]
        if k == 0:
            plate = [(a + 1.5, foot), *plate[1:], (a, 6.6)]
        if k == 5:
            plate = [plate[0], (b - 3.1, foot), (b, 7.6), *plate[2:]]
        s.take(slab(plate, SKIRT_X + 0.13 * (k % 2), 0.16, (0.12, -0.06, 0.2)[k % 3]))
    s.take(bar((0.26, 27.6, 0.26), (SKIRT_X - 0.35, -0.5, 10.12), 1))
    if fine:
        s.take(bar((0.24, 24.0, 0.24), (SKIRT_X - 1.0, -1.5, 9.55), 2, T.GRIME))
        for y in np.r_[PLATES[:-1] + 0.35, 12.6]:
            s.take(bar((0.5, 0.5, 1.0), (SKIRT_X, y, 9.85), y))
    # Lamp, and a hook on the nose.
    lamp = [(0.4, -0.7), (0.78, -0.2), (0.86, 0.4)]
    s.take(T.lathe(lamp, (6, 9)[fine], crease=50), T.AHEAD, (7.1, 10.4, 10.35))
    s.take(T.lathe([(0.86, 0), (0, 0.15)], (6, 9)[fine], uv=T.disc(T.GLASS, 0.9)), T.AHEAD, (7.1, 10.78, 10.35))
    s.take(bar((0.5, 0.6, 1.0), (7.1, 10.3, 9.4)))
    s.take(bar((0.55, 0.9, 1.5), (4.2, 15.75, 5.6), 4, T.GRIME))
    # The air intake behind the fighting compartment.
    s.take(hull_paint(bar((1.7, 3.6, 2.0), (7.35, -8.9, 10.3))))
    return s


def hull(fine):
    s = T.Solid()
    s.take(bar((10.4, 24.0, 6.8), (0, -3.9, 5.4), 1, T.GRIME))
    # The nose, from under it up to the foot of the driver's plate: a side outline drawn out to both sides.
    line = np.array([(11.0, 1.9), (14.4, 3.2), (15.6, 6.4), (15.0, 8.4), (7.6, 9.9), (7.6, 1.9)])
    v = np.concatenate([np.column_stack([np.full(6, x), line]) for x in (-5.15, 5.15)])
    nose = T.Solid()
    nose.mesh(v, [f for i in range(4) for f in ((i, i + 7, i + 1), (i, i + 6, i + 7))]
              + [(6, 6 + i + 1, 6 + i) for i in range(1, 5)][::1] + [(0, i, i + 1) for i in range(1, 5)], T.patch(v), 25)
    s.take(hull_paint(outward(nose, (0, 10, 6))))
    a, b = 8.55, 8.3
    s.take(hull_paint(loft([(-a, -6.8), (a, -6.8), (a, 7.3), (a - 0.6, 8.35), (0.6 - a, 8.35), (-a, 7.3)],
                           [(-b, -6.8), (b, -6.8), (b, 7.0), (b - 0.6, 7.9), (0.6 - b, 7.9), (-b, 7.0)], 9.0, 12.4)))
    s.take(hull_paint(loft([(-7.4, -16.4), (7.4, -16.4), (7.4, -6.7), (-7.4, -6.7)],
                           [(-6.5, -15.6), (6.5, -15.6), (6.5, -6.7), (-6.5, -6.7)], 9.0, [11.3, 11.3, 11.95, 11.95])))
    s.take(bar((10.2, 0.6, 5.0), (0, -16.0, 6.4), 3, T.GRIME))
    for x, y, w, d in ((-3.5, 6.35, 3.1, 2.1), (3.5, 6.35, 3.1, 2.1)):
        s.take(hull_paint(bar((w, d, 0.36), (x, y, 12.5))))
    for x in (-3.3, 3.3):
        s.take(hull_paint(moved(T.block((5.2, 6.0, 0.3), fine=NEAR), (x, -11.2, 11.72), T.turned(0, 4.2))))
    # The driver's visor, the gunner's ball, the silencer across the tail.
    s.take(hull_paint(bar((2.7, 0.7, 1.0), (3.4, 8.35, 11.25))))
    s.take(bar((1.7, 0.06, 0.26), (3.4, 8.74, 11.2), 0, T.DARK))
    s.take(T.lathe([(1.15, 0), (0.95, 0.5), (0.35, 0.75), (0.24, 1.7), (0, 1.7)], (6, 9)[fine], crease=50), T.AHEAD, (-3.5, 8.0, 11.0))
    s.take(T.lathe([(0, -4.4), (1.15, -4.3), (1.15, 4.3), (0, 4.4)], (6, 9)[fine], box=T.RUBBER, crease=50), T.OUT, (0, -17.2, 7.7))
    left = flank(fine)
    s.take(left)
    s.take(left, mirror=True)
    return s


def outward(solid, middle):
    """Turn each face of a convex part to look away from its middle."""
    s = T.Solid()
    p, uv, n, g = solid.all()
    flat = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    back = np.einsum("ij,ij->i", flat, p.mean(1) - middle) < 0
    p[back], uv[back] = p[back][:, ::-1], uv[back][:, ::-1]
    flat[back] *= -1
    n = np.repeat((flat / np.linalg.norm(flat, axis=1, keepdims=True))[:, None], 3, 1)
    s.add(p, uv, n, g[0])
    return s


GUN = np.array([(1.55, -0.2), (1.45, 0.7), (1.1, 1.0), (1.1, 3.0), (0.86, 3.2), (0.8, 5.0), (0.62, 5.2), (0.52, 16.2)])
GUN_AT = (0, 5.4, 15.0)
RING = [(6.7, 4.0), (6.95, 1.0), (6.95, -4.4), (6.2, -6.9), (4.0, -8.7), (0, -9.2)]


def gun_uv(v):
    up = v[:, 0] / np.maximum(np.hypot(v[:, 0], v[:, 1]), 1e-6)
    return np.stack([BARREL[0] + 3 + (v[:, 2] + 0.2) / 16.4 * (BARREL[2] - 6), BARREL[1] + BARREL[3] / 2 - up * (BARREL[3] / 2 - 3)], -1)


def turret(fine):
    s = T.Solid()
    s.take(T.lathe([(5.3, 12.2), (5.3, 12.9)], (10, 16)[fine], box=T.GRIME), at=(0, -0.9, 0))
    s.take(turret_paint(loft([(-4.4, -6.6), (4.4, -6.6), (5.2, -4.8), (5.2, 2.6), (4.2, 5.2), (-4.2, 5.2), (-5.2, 2.6), (-5.2, -4.8)],
                             [(-3.5, -6.0), (3.5, -6.0), (4.1, -4.5), (4.1, 2.2), (3.4, 4.0), (-3.4, 4.0), (-4.1, 2.2), (-4.1, -4.5)],
                             12.8, [17.1] * 4 + [16.7] * 2 + [17.1] * 2)))
    s.take(turret_paint(bar((5.0, 1.5, 3.3), (0, 5.0, 14.95))))
    sides = (7, 10)[fine]
    s.take(T.lathe(GUN if fine else GUN[[0, 2, 3, 5, 7]], sides, uv=gun_uv, crease=45), T.AHEAD, GUN_AT)
    # Two chambers of the muzzle brake, open between their rims.
    brake = [(0.55, 16.1), (0.98, 16.4), (0.98, 17.0), (0.6, 17.05), (0.6, 17.75), (0.98, 17.8), (0.98, 18.3), (0.6, 18.35), (0.6, 19.0),
             (0.9, 19.05), (0.9, 19.5), (0.4, 19.5)]

    def brake_uv(v):
        r = np.hypot(v[:, 0], v[:, 1])
        dark = (r < 0.7) & (v[:, 2] > 16.9)
        uv = T.patch(v, shift=4)
        uv[dark] = T.DARK[0] + 12, T.DARK[1] + 12
        return uv
    s.take(T.lathe(brake, sides, uv=brake_uv, crease=30), T.AHEAD, GUN_AT)
    s.take(T.lathe([(0.42, 0), (0, 0)], sides, uv=T.disc(T.DARK, 1)), T.AHEAD, (GUN_AT[0], GUN_AT[1] + 19.49, GUN_AT[2]))
    # The commander's cupola, its glass and its lid.
    at = (0, -3.5, 17.0)
    rim = [(2.5, -0.3), (2.4, 0.45), (2.05, 0.6), (1.95, 1.75), (2.15, 1.9), (2.1, 2.3), (1.5, 2.45), (0, 2.45)]
    s.take(T.lathe(rim if fine else [rim[k] for k in (0, 1, 2, 4, 5, 7)], (9, 14)[fine], shift=5, crease=35), at=at)
    for k in range(5):
        turn = T.turned(2, 90 + (k - 2) * 72)
        s.take(bar((0.12, 1.25, 0.6), (0, 0, 0), 0, T.DARK), turn, np.add(at, turn @ [2.05, 0, 1.2]))
    if fine:
        s.take(bar((1.7, 0.35, 0.25), (0, -3.5, 19.5), 2))
    for x in (-2.1, 2.1):
        s.take(turret_paint(bar((2.5, 2.1, 0.34), (x, 0.9, 17.2))))
    # The plates round it, standing off on brackets, with daylight between.
    half = np.array(RING)
    line = np.concatenate([half, half[-2::-1] * [-1, 1]])[::-1]
    run = np.r_[0, np.cumsum(np.hypot(*np.diff(line, axis=0).T))]
    n = len(line)
    way = np.gradient(line, axis=0)
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    out = np.stack([way[:, 1], -way[:, 0]], -1)
    if (out[0] @ line[0]) < 0:
        out = -out
    low, high = np.full(n, 13.1), np.full(n, 16.5)
    low[[0, -1]] += 0.5
    ring = [np.column_stack([line - out * d, z]) for d, z in ((0, low), (0, high), (0.22, high), (0.22, low))]
    v = np.stack(ring + ring[:1], 1).reshape(-1, 3)
    uv = np.stack([WRAP[0] + 3 + np.repeat(run, 5) / run[-1] * (WRAP[2] - 6),
                   WRAP[1] + 2 + (16.5 - v[:, 2]) / 3.4 * (WRAP[3] - 4)], -1)
    f = T.grid(n, 5)
    f = np.concatenate([f, [(0, 1, 2), (0, 2, 3), (n * 5 - 5, n * 5 - 3, n * 5 - 4), (n * 5 - 5, n * 5 - 2, n * 5 - 3)]])
    p = v[f[0]]
    if np.cross(p[1] - p[0], p[2] - p[0])[:2] @ out[0] < 0:
        f = f[:, ::-1]
    s.mesh(v, f, uv, 40)
    for side in (-1, 1):
        for y in (2.6, -1.0, -4.4) if fine else (2.6, -4.4):
            s.take(bar((2.6, 0.4, 0.4), (side * 5.6, y, 16.1), y))
    return s


def vehicle(fine):
    s = T.Solid()
    s.take(hull(fine))
    s.take(turret(fine))
    left = running(fine)
    s.take(left)
    s.take(left, mirror=True)
    p, uv, n, gloss = s.all()
    return p + [0, 0, T.STONE], uv, n, gloss


# ---------------------------------------------------------------- paint

SAND = np.array([214, 177, 114.])
PALE = np.array([222, 192, 134.])
GREEN = np.array([108, 108, 74.])
DEEP = np.array([78, 56, 32.])
RUST = np.array([122, 74, 42.])
MUD = np.array([128, 100, 70.])
STEEL = np.array([88, 74, 64.])
SOOT = np.array([30, 26, 22.])


def lumps(p, cell, seed):
    """Soft spots in space, from 0 to 1."""
    g = np.random.default_rng(seed).random((32, 32, 32))
    q = np.asarray(p, float) / cell + 200.5
    i = np.floor(q).astype(int)
    f = q - i
    f = f * f * (3 - 2 * f)
    out = 0
    for k in range(8):
        d = np.array([k & 1, k >> 1 & 1, k >> 2])
        j = (i + d) % 32
        out = out + g[j[..., 0], j[..., 1], j[..., 2]] * np.prod(np.where(d, f, 1 - f), -1)
    return out


def camouflage(p):
    """How green a place is: slanted bands with soft, wandering edges, as if sprayed."""
    q = p[..., 1] * 0.86 - p[..., 2] * 0.62 + p[..., 0] * 0.55
    wave = np.sin(q * math.tau / 6.0 + 2.6 * (lumps(p, 5.5, 5) - 0.5)) + 1.1 * (lumps(p, 3.1, 6) - 0.5)
    return np.clip((wave - 0.42) / 0.5, 0, 1)


def coat(shape, rng, green=0.0, wear=1.0):
    c = T.mix(np.tile(SAND, (*shape, 1)), GREEN, np.broadcast_to(green, shape) * 0.92)
    c = c * (0.86 + 0.28 * T.noise(shape, 17, rng) * (0.8 + 0.4 * T.noise(shape, 4, rng)))[..., None]
    c = T.mix(c, PALE, (T.noise(shape, 21, rng) - 0.58) * 0.8)
    return T.mix(c, RUST, np.clip(T.noise(shape, 1.8, rng) * T.noise(shape, 13, rng) - 0.56, 0, 1) * 2.4 * wear)


def blur(a, r):
    return np.asarray(Image.fromarray((np.clip(a, 0, 1) * 255).astype("u1")).filter(ImageFilter.GaussianBlur(r)), float) / 255


def surface(p, uv, n, axis):
    """The place and direction behind each pixel of the sheet that a face covers, the outermost one first."""
    tall = p @ axis if axis is not None else np.zeros(p.shape[:2])
    at = np.concatenate([uv, tall[..., None]], -1).reshape(-1, 3)
    _, face, part = raster(at, np.arange(len(at)).reshape(-1, 3), *T.SHEET, False)
    share = np.concatenate([1 - part.sum(-1, keepdims=True), part], -1)[..., None]
    k = np.maximum(face, 0)
    return face >= 0, (p[k] * share).sum(2), (n[k] * share).sum(2)


def paint(shape, stone):
    rng = np.random.default_rng(3707)
    sheet = np.tile(SAND, (T.SHEET[1], T.SHEET[0], 1))
    p, uv, n, _ = shape
    p = p - [0, 0, T.STONE]
    mid = uv.mean(1)

    def put(box, c):
        x, y, w, h = box
        c = np.pad(c, ((2, 2), (2, 2), (0, 0)), "edge")
        sheet[y - 2:y + h + 2, x - 2:x + w + 2] = c[:T.SHEET[1] - y + 2]

    def pixels(box):
        return np.meshgrid(np.arange(box[2]) + 0.5, np.arange(box[3]) + 0.5)

    def plate(name, box, axis):
        """One flat picture, painted from the vehicle's own shape."""
        x, y, w, h = box
        own = ((mid > [x, y]) & (mid < [x + w, y + h])).all(1)
        # Both sides share these pictures. They are painted from the left one.
        if axis is X:
            own &= p[:, :, 0].mean(1) > 0
        elif axis is not None:
            own &= (np.abs(on(name, p) - uv) < 1).all((1, 2))
        ok, place, way = (a[y:y + h, x:x + w] for a in surface(p[own], uv[own], n[own], axis))
        free = T.openness(p, place[ok], way[ok] / np.maximum(np.linalg.norm(way[ok], axis=1, keepdims=True), 1e-6), 40)
        c = coat((h, w), rng, np.where(ok, camouflage(place), 0))
        # Where the shape turns or steps, the paint is worn on the high side and dirt lies on the low one.
        tall = np.where(ok, place @ axis if axis is not None else 0, 0)
        turn = np.zeros((h, w))
        step = np.zeros((h, w))
        for k in (0, 1):
            for d in (-1, 1):
                there = np.roll(ok, d, k)
                turn = np.maximum(turn, ok & (~there | (np.linalg.norm(way - np.roll(way, d, k), axis=-1) > 0.25)))
                rise = np.where(ok & there, tall - np.roll(tall, d, k), 0)
                turn = np.maximum(turn, rise > 0.4)
                step = np.maximum(step, rise < -0.4)
        c = T.mix(c, DEEP * 0.6, blur(step, 1.1) * 1.5)
        c = T.mix(c, PALE, blur(turn, 0.6) * (0.45 + 0.75 * T.noise((h, w), 5, rng)) * 0.95)
        shade = np.ones((h, w))
        shade[ok] = 0.55 + 0.45 * free ** 0.8
        c = c * shade[..., None]
        mud = np.clip((8.8 - place[..., 2]) / 5.0, 0, 1) * ok * (axis is not Z)
        c = T.mix(c, MUD * 0.8, mud * (T.noise((h, w), 9, rng) * 0.9 - 0.25))
        return c, place, ok

    def dot(c, d, light=0.75):
        """A bolt: a pale head and the dark under it, from its distance in pixels right and down."""
        c = T.mix(c, DEEP * 0.5, T.line(np.hypot(d[0] - 0.3, d[1] - 0.9), 1.0) * 0.7)
        return T.mix(c, PALE, T.line(np.hypot(*d), 0.75) * light)

    for name, (box, _, _, axis, (a0, a1), (b0, b1)) in CHARTS.items():
        c, place, ok = plate(name, box, axis)
        gx, gy = pixels(box)
        a, b = a0 + (gx - 2) / (box[2] - 4) * (a1 - a0), b0 + (gy - 2) / (box[3] - 4) * (b1 - b0)
        ka, kb = (box[2] - 4) / (a1 - a0), (box[3] - 4) / (b1 - b0)

        def bolts(c, points):
            for u, v in points:
                c = dot(c, ((a - u) * ka, (b - v) * kb))
            return c

        def seam(c, d, where=True):
            return T.seam(c, np.where(where, d, 9))
        if name == "skirt":
            for y in PLATES[1:-1]:
                c = T.mix(c, SOOT, T.line((a - y) * ka, 0.6, 1.2) * 0.8)
            streak = np.tile(T.noise((1, box[2]), 3, rng), (box[3], 1))
            c = T.mix(c, DEEP, (streak - 0.7) * 0.8)
            c = bolts(c, [(y + d, -9.3) for y in PLATES[:-1] for d in (0.5, 4.0)])
        if name == "side":
            c = seam(c, (a - 0.6) * ka)
            vent = (np.abs(a + 8.9) < 1.6) & (np.abs(b + 10.3) < 0.85)
            c = T.mix(c, SOOT, vent * np.clip(0.6 + np.sin(b * math.tau / 0.5), 0, 1) * 0.85)
            c = bolts(c, [(y, z) for y in np.arange(-6.2, 7.2, 1.7) for z in (-12.0, -9.6)])
        if name == "deck":
            y = -b
            for x in (-3.3, 3.3):
                vent = (np.abs(a - x) < 2.2) & (np.abs(y + 11.2) < 2.6)
                c = T.mix(c, SOOT, vent * np.clip(0.45 + np.sin(y * math.tau / 0.85), 0, 1) * 0.85)
            c = seam(c, a * ka, (y < -7) & (y > -15.6))
            box_d = np.maximum(np.abs(a) - 3.0, np.abs(y - 11.6) - 2.0)
            c = seam(c, box_d * ka)
            c = bolts(c, [(x, -v) for x in np.arange(-3.0, 3.1, 1.2) for v in (9.2, 14.0)])
            c = bolts(c, [(s * x, -v) for s in (-1, 1) for x, v in ((4.4, 9.2), (4.4, 11.6), (4.4, 14.0), (2.6, 5.7), (4.4, 5.7))])
            c = T.mix(c, SOOT, np.clip((np.hypot(a, y + 0.9) - 6.2) / -0.8, 0, 1) * (y < 5) * 0.25)
        if name == "front":
            z = -b
            c = bolts(c, [(x, -v) for x in np.arange(-4.6, 4.7, 1.15) for v in (4.0, 8.0)])
            c = bolts(c, [(x, -v) for x in (-7.2, -5.9, -1.2, 0.6, 5.9, 7.2) for v in (9.9, 12.0)])
        if name == "roof":
            c = seam(c, (-b - 2.2) * kb)
        if name == "face":
            c = bolts(c, [(s * 2.1, -v) for s in (-1, 1) for v in (13.7, 14.95, 16.2)])
        if name == "cheek":
            c = seam(c, (a + 1.4) * ka)
        put(box, c)

    c, place, ok = plate("wrap", WRAP, None)
    gx, gy = pixels(WRAP)
    for k in range(1, 8):
        c = T.seam(c, gx - k * WRAP[2] / 8, 0.5, 0.7)
        for side in (-5, 5):
            for v in (6, 31):
                c = dot(c, (gx - k * WRAP[2] / 8 - side, gy - v))
    edge = np.minimum(gy, WRAP[3] - gy)
    put(WRAP, T.mix(c, PALE, np.clip(1.6 - edge / 2, 0, 1) * 0.55))

    # The gun, in the same bands, dark below.
    gx, gy = pixels(BARREL)
    along = gx / BARREL[2] * 16.4
    up = 1 - gy / BARREL[3] * 2
    c = coat(gx.shape, rng, camouflage(np.stack([up * 0, along + 5.4, 15 + up], -1)))
    c = T.mix(c, PALE, np.clip(up - 0.2, 0, 1) * 0.5) * (1 - 0.4 * np.clip(-up * 1.6, 0, 1))[..., None]
    for y in (1.0, 3.1, 5.1):
        c = T.mix(c, DEEP * 0.6, T.line((along - y - 0.2) * 9.7, 1.0, 1.2) * 0.75)
    put(BARREL, c)

    # The tracks: eight shoes, each with a worn bar and a dark joint.
    gx, gy = pixels(T.TREAD)
    at = gx % 16 - 8
    c = T.mix(np.tile(STEEL, (*gx.shape, 1)), MUD * 0.8, 0.1 + 0.7 * T.noise(gx.shape, 6, rng))
    c = T.mix(c, SOOT, T.line(np.abs(at) - 8, 1.7, 1.2))
    c = T.mix(c, [176, 158, 138], T.line(np.abs(at) - 3.6, 0.5) * 0.6)
    c = T.mix(c, SOOT, np.maximum(T.line(gy - 13, 0.9), T.line(gy - 35, 0.9)) * 0.6)
    put(T.TREAD, T.mix(c, RUST, np.clip(T.noise(gx.shape, 3, rng) - 0.6, 0, 1) * 1.6))
    for box, tone in ((T.SIDE, 1.0), (T.INNER, 0.55)):
        gx, gy = pixels(box)
        c = T.mix(np.tile(STEEL * tone, (*gx.shape, 1)), MUD * tone, T.noise(gx.shape, 5, rng) * 0.6)
        put(box, T.mix(c, SOOT, T.line(np.abs(gx % 16 - 8) - 7.6, 1.6, 1.0)))

    # Wheels: a black tyre on a sand dish; spokes on the idler and the drive wheel.
    for box, tyre, spokes, hub in ((T.WHEEL, 0.76, 0, 0.3), (T.IDLER, 0.9, 7, 0.24), (T.SPROCKET, 1.2, 7, 0.36)):
        gx, gy = pixels(box)
        half = box[2] / 2 - 1.5
        r, a = np.hypot(gx - box[2] / 2, gy - box[3] / 2) / half, np.arctan2(gy - box[3] / 2, gx - box[2] / 2)
        c = T.mix(coat(r.shape, rng), MUD, T.noise(r.shape, 8, rng) * 0.35)
        if spokes:
            off = np.abs((a * spokes / math.tau) % 1 - 0.5) * math.tau / spokes * r
            gap = np.clip((off - 0.085) * 22, 0, 1) * np.clip((r - hub - 0.05) * 18, 0, 1) * np.clip((0.74 - r) * 18, 0, 1)
            c = T.mix(c, SOOT, gap * 0.92)
        c = T.mix(c, DEEP * 0.5, T.line((r - hub) * half, 1.0, 1.8) * 0.8)
        c = T.mix(c, PALE, np.clip(1.2 - r / hub * 1.3, 0, 1) * 0.7)
        c = T.mix(c, PALE, T.line((r - min(tyre, 1) * 0.94) * half, 0.8, 1.2) * 0.55)
        for k in range(6):
            t = k * math.tau / 6
            c = dot(c, ((r * np.cos(a) - 0.48 * math.cos(t)) * half, (r * np.sin(a) - 0.48 * math.sin(t)) * half), 0.6 * (not spokes))
        rubber = T.mix(np.tile(np.array([52, 46, 42.]), (*r.shape, 1)), MUD, T.noise(r.shape, 5, rng) * 0.35)
        put(box, T.mix(c, rubber, np.clip((r - tyre) * half, 0, 1)))

    # Plain patches for the small parts.
    sheet[256:, 512:] = coat((256, 256), rng, T.noise((256, 256), 60, rng) * 0.25)
    gx, _ = pixels(T.GRIME)
    put(T.GRIME, T.mix(coat(gx.shape, rng) * 0.62, MUD * 0.6, T.noise(gx.shape, 13, rng) * 0.6))
    gx, _ = pixels(T.RUBBER)
    put(T.RUBBER, T.mix(np.tile(STEEL * 0.8, (*gx.shape, 1)), RUST, T.noise(gx.shape, 6, rng) * 0.7))
    gx, gy = pixels(T.GLASS)
    put(T.GLASS, T.mix(np.tile([196, 190, 170.], (*gx.shape, 1)), [255, 252, 240], T.line(np.hypot(gx - 9, gy - 9), 2, 3)))
    put(T.DARK, np.tile(SOOT * 0.8, (T.DARK[3], T.DARK[2], 1)))
    sheet[0:256, 512:768] = stone
    return Image.fromarray(np.clip(sheet + 0.5, 0, 255).astype("u1"))


def source(name):
    return subprocess.check_output(["git", "show", f"{SOURCE}:{NAME}/{name}"], cwd=ROOT)


def build():
    manifest = json.loads(source("manifest.json"))
    shapes = vehicle(NEAR), vehicle(FAR)
    stone = np.asarray(Image.open(T.KEPT / "stone.png").convert("RGB"), float)
    sheet = io.BytesIO()
    with ProcessPoolExecutor(2) as pool:
        painted, *copies = pool.submit(paint, shapes[0], stone), *(pool.submit(T.level, k, faces) for k, faces in enumerate(shapes))
        painted, copies = painted.result(), [c.result() for c in copies]
    painted.save(sheet, "WEBP", quality=T.QUALITY, method=6)
    files = {"mesh.i": b"", "mesh.v": b"", "paint.webp": sheet.getvalue(), "poses.f32": source("poses.f32"), "skin.v": b""}
    levels, every = [], []
    for v, i, hold in copies:
        levels.append({"corners": [len(files["mesh.v"]) // 24, len(v)], "indices": [len(files["mesh.i"]) // 2, int(i.size)]})
        every.append(v["p"])
        for name, data in (("mesh.v", v), ("mesh.i", i), ("skin.v", hold)):
            files[name] += data.tobytes()
    p = np.concatenate(every)
    manifest["models"]["panzer"] = {"high": round(float(p[:, 2].max()), 3), "levels": levels,
                                    "radius": round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3)}
    manifest["sha256"] = {name: hashlib.sha256(data).hexdigest() for name, data in files.items()}
    print([(x["indices"][1] // 3, x["corners"][1]) for x in levels], "triangles, corners;", sum(map(len, files.values())), "bytes")
    files["manifest.json"] = (json.dumps(manifest, sort_keys=True) + "\n").encode()
    return files


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--out", type=Path, default=ROOT / NAME)
    ask = ask.parse_args()
    files = build()
    if ask.check:
        wrong = [name for name, data in files.items() if (ROOT / NAME / name).read_bytes() != data]
        raise SystemExit(f"These differ from the pack: {', '.join(wrong)}" if wrong else 0)
    ask.out.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        (ask.out / name).write_bytes(data)


if __name__ == "__main__":
    main()
