#!/usr/bin/env python3
"""Build the 3D map's Rocket Artillery: `assets/tabletop/unit-rockets/`.

    python3 tools/art/tabletop/units/wheels.py             write the pack
    python3 tools/art/tabletop/units/wheels.py --check     rebuild it in memory and compare it with the pack
    python3 tools/art/tabletop/units/wheels.py --out DIR   write it somewhere else

Needs NumPy and Pillow. It is a BM-21 on the Ural-375D truck, measured in metres from the ground, its middle at 0, and drawn SCALE map
units to the metre. `wheels-parts.json` has its published sizes with their sources; the build stops if the model is more than 5% away
from one. Every shape, colour and movement is a number in this file or in `bake.py`, which says how the paint is made. The stone is
the Tank's.
"""
import argparse
import json
import math
from pathlib import Path

import numpy as np

import bake
import sizes
from bake import AHEAD, FAR, FINE, MATS, NEAR, OUT, ROOT, STONE, WHOLE, Body, Flat, Patch, Tread, mix, noise3, turned

PACK = ROOT / "assets/tabletop/unit-rockets"
PARTS = Path(__file__).with_name("wheels-parts.json")
SIZE, QUALITY = (1024, 1024), 88
SCALE = sizes.MEASURE["rockets"][1]

# Metres.
R, HALF, TRACK = 0.63, 0.185, 1.0  # a wheel's radius, half its width, how far out its middle is
AXLES = (2.475, -1.075, -2.475)
HUB = [(0.6 * R, 0.15), (0.53 * R, 0.07), (0.36 * R, 0.08), (0.33 * R, 0.17), (0.2 * R, 0.2), (0.17 * R, 0.21), (0, 0.22)]
PIVOT, RISE = np.array([0, -2.95, 2.1]), 33  # what the tubes turn about, and how far they are raised as it stands
ACROSS, UP, BORE = 0.163, 0.172, 0.068
TAIL, LIP, FRONT, LOW = -0.55, 1.5, 2.45, 0.2  # along the tubes from the pivot: the ends of the case and the mouths; the lowest row
WIDE, TOP = 5 * ACROSS + 0.045, LOW + 3 * UP + 0.12

# Bones: the stone, the truck on its springs, the tubes, ten rockets, the six wheels, left and right by turns, then the hood.
TRUCK, TUBES, ROCKET, SALVO, ROLLS, HOOD = 1, 2, 3, 10, 13, 19
BURST = 1  # the wheel whose tyre bursts when the truck is lost: the front right
FIRED = [(9, 3), (0, 3), (7, 2), (2, 2), (5, 3), (8, 1), (1, 1), (6, 0), (3, 0), (4, 2)]  # the tubes that fire, as (across, up)


class Metres(Body):
    """A Body measured in metres: smaller bevels, and `grown` to map units."""

    def box(self, size, at, fine, mat="paint", bevel=0.022, turn=np.eye(3), taper=(1, 1), chart=""):
        super().box(size, at, fine, mat, bevel, turn, taper, chart)

    def grown(self, scale=SCALE):
        self.rows["p"] = [p * scale for p in self.rows["p"]]
        return self


def arch(y, wide, high, foot, fine, square=3.6, drop=0.34):
    """An outline across the vehicle: up one side, over a rounded top, down the other."""
    t = np.linspace(0, math.pi, 25 if fine == WHOLE else 9 if fine else 5)
    c, s = np.cos(t), np.sin(t)
    x, z = np.sign(c) * np.abs(c) ** (2 / square) * wide, high - drop + drop * np.abs(s) ** (2 / square)
    x, z = np.concatenate([[wide], x, [-wide]]), np.concatenate([[foot], z, [foot]])
    return np.column_stack([x, np.full(len(x), y), z])


def plan(z, wide, y0, y1, r, fine):
    """A rounded rectangle at one height."""
    n = 7 if fine == WHOLE else 3 if fine else 2
    out = []
    for cx, cy, a0 in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        for a in np.radians(np.linspace(a0, a0 + 90, n)):
            out.append([cx * (wide - r) + r * math.cos(a), (y1 - r if cy > 0 else y0 + r) + r * math.sin(a), z])
    return np.array(out)


def opens(b, lid, skin, foot, inside):
    """Part a skin into what stays on `b` and what lifts off with `lid`: its faces that lie wholly above `foot`. The lid gets an
    inside, painted from the chart `inside`, which nobody sees until it opens. The halves keep the light of the whole, so that no seam shows while it is shut."""
    up = skin.get("p")[..., 2].min(1) > foot
    for to, own in ((b, ~up), (lid, up)):
        to.put(*(skin.get(k)[own] for k in skin.KEYS))
    p, n = skin.get("p")[up], skin.get("n")[up]
    # Two centimetres thick: on the very same place the inside would show instead of the outside.
    lid.put((p - 0.02 * n)[:, ::-1], -n[:, ::-1], "paint", inside, ring=bake.LID)


def both(b, side):
    b.take(side)
    b.take(side, mirror=True)


def bar(b, a, c, wide, fine, mat="steel", chart="", sides=6):
    """A round rod from one place to another."""
    a, c = np.asarray(a, float), np.asarray(c, float)
    way = (c - a) / np.linalg.norm(c - a)
    x = np.cross(way, [0.1, 0.2, 1] if abs(way[2]) < 0.9 else [1, 0, 0])
    x /= np.linalg.norm(x)
    b.round([(wide, 0), (wide, np.linalg.norm(c - a))], 12 if fine == WHOLE else sides if fine else 3, a, np.stack([x, np.cross(way, x), way], 1), mat, chart=chart)


# ---------------------------------------------------------------- the truck

COWL, BACK = 1.98, 1.07  # the front and the back of the cab


def cab(b, fine):
    whole = fine == WHOLE
    b.loft([plan(z, w, BACK, y1, r, fine) for z, w, y1, r in (
        (1.12, 0.97, COWL - 0.04, 0.07), (1.3, 1.0, COWL, 0.09), (1.95, 1.0, COWL, 0.1), (2.08, 0.97, COWL - 0.03, 0.1))],
        crease=50, wrap=True, ends=(False, True))
    # The glass stands inside its posts, under a domed roof with a lip over the windscreen.
    b.loft([plan(z, w, BACK + 0.05, y1, 0.13, NEAR if fine else FAR) for z, w, y1 in ((2.06, 0.915, COWL - 0.07), (2.55, 0.83, COWL - 0.23))], "glass", 50, True)
    roof = [(2.47, 0.86, BACK, COWL - 0.17, 0.12), (2.53, 0.9, BACK - 0.02, COWL - 0.1, 0.14), (2.6, 0.87, BACK, COWL - 0.15, 0.16),
            (2.655, 0.74, BACK + 0.1, COWL - 0.29, 0.16), (2.68, 0.45, BACK + 0.25, COWL - 0.42, 0.08)]
    b.loft([plan(z, w, y0, y1, r, fine) for z, w, y0, y1, r in (roof if fine else [roof[1], roof[2], roof[4]])], crease=60, wrap=True, ends=(False, True))
    lean = math.degrees(math.atan2(0.16, 0.49))
    side = Metres()
    side.box((0.075, 0.085, 0.52), (0.845, COWL - 0.19, 2.3), fine, turn=turned(0, lean) @ turned(1, -9))
    side.box((0.075, 0.13, 0.52), (0.875, BACK + 0.08, 2.3), fine, turn=turned(1, -9))
    if fine:
        side.box((0.05, 0.05, 0.5), (0.885, COWL - 0.38, 2.3), fine, turn=turned(1, -9))
        # The mirror on its long arm.
        side.box((0.2, 0.025, 0.025), (1.06, COWL - 0.02, 2.17), fine, "steel", 0.006, turned(1, -25))
        side.box((0.17, 0.04, 0.29), (1.135, COWL, 2.34), fine, "paint", 0.02)
    both(b, side)
    b.box((0.06, 0.07, 0.52), (0, COWL - 0.13, 2.3), fine, turn=turned(0, lean))
    # The air intake on the right front corner, a pipe under a mushroom.
    b.round([(0.055, 1.62), (0.06, 2.1), (0.1, 2.2), (0.125, 2.24), (0.125, 2.36), (0.09, 2.4), (0, 2.41)] if fine else [(0.06, 1.7), (0.12, 2.24), (0.11, 2.4), (0, 2.41)],
            16 if whole else 7 if fine else 4, (-0.93, COWL + 0.1, 0))
    if not whole:
        return
    d = Metres()
    for y in (BACK + 0.1, COWL - 0.12):
        d.box((0.02, 0.02, 0.9), (1.005, y, 1.62), fine, "dark", 0.005)
    d.box((0.02, 0.72, 0.02), (1.005, (BACK + COWL) / 2, 1.19), fine, "dark", 0.005)
    d.box((0.03, 0.74, 0.022), (1.0, (BACK + COWL) / 2, 1.86), fine, bevel=0.008)
    d.box((0.05, 0.17, 0.035), (1.02, BACK + 0.25, 1.86), fine, "steel", 0.012)
    for z in (1.4, 1.8):
        d.box((0.05, 0.05, 0.1), (1.01, COWL - 0.1, z), fine, bevel=0.015)
    # Wipers, seen on the glass, and the marker lamps on the roof.
    d.box((0.018, 0.02, 0.42), (0.45, COWL - 0.09, 2.27), fine, "dark", 0.005, turned(0, lean) @ turned(1, 42))
    both(b, d)
    for x in (-0.14, 0, 0.14):
        b.box((0.07, 0.07, 0.05), (x, COWL - 0.2, 2.67), fine, "lamp", 0.02)


NOSE = 3.06
HINGE = np.array([0, COWL - 0.08, 2.03])  # the hood opens from the front, on hinges under the windscreen


def bay(b, fine):
    """What the open hood uncovers: a dark well with the engine in it."""
    y0, y1 = COWL - 0.03, NOSE - 0.01
    well = Metres()
    if fine:
        rim = [[(-w, y, z), (-w + 0.1, y, 1.3), (w - 0.1, y, 1.3), (w, y, z)] for y, w, z in ((y0, 0.78, 1.66), (y1, 0.55, 1.36))]
        well.loft(rim, "dark", 20, chart="black")
        well.mesh([(-0.76, y0, 1.3), (0.76, y0, 1.3), (0.7, y0, 1.94), (-0.7, y0, 1.94)], [(0, 1, 2), (0, 2, 3)], "dark", 20, "black")
        # The block between its two banks of cylinders, and the round air cleaner on top.
        well.box((0.34, 0.86, 0.3), (0, 2.42, 1.46), fine, "steel", chart="iron")
        for s in (-1, 1):
            well.box((0.2, 0.8, 0.16), (s * 0.3, 2.42, 1.56), fine, "steel", turn=turned(1, s * 40), chart="olive")
        well.round([(0.19, 1.6), (0.19, 1.74), (0, 1.76)], 10, (0, 2.3, 0), chart="olive")
    else:
        # From afar a dark gutter and the wall behind it are enough.
        well.loft([[(-w, y, z), (0, y, 1.3), (w, y, z)] for y, w, z in ((y0, 0.78, 1.66), (y1, 0.55, 1.36))], "dark", 20, chart="black")
        well.mesh([(-0.78, y0, 1.66), (0.78, y0, 1.66), (0, y0, 2.0)], [(0, 1, 2)], "dark", 20, "black")
    well.rows["ring"] = [np.full(len(r), bake.LID) for r in well.rows["ring"]]
    b.take(well, ring=bake.LID)


def bonnet(b, lid, fine):
    # From afar the grille is only painted, so the bonnet itself reaches as far as its frame.
    end = NOSE if fine else NOSE + 0.07
    rows = [(COWL - 0.08, 0.8, 2.03), (2.26, 0.76, 2.02), (2.75, 0.66, 1.94), (2.95, 0.6, 1.86), (3.02, 0.585, 1.8), (end, 0.565, 1.72)]
    skin = Metres()
    skin.loft([arch(y, w, z, 1.18, fine) for y, w, z in (rows if fine else [rows[0], rows[2], rows[5]])][::-1], crease=50)
    if whole_(fine):
        b.take(skin)
    else:
        opens(b, lid, skin, 1.19, "olive")
        bay(b, fine)
    face = arch(end, 0.565, 1.72, 1.06, fine)
    b.mesh(face, [(0, k, k + 1) for k in range(1, len(face) - 1)], "dark" if fine else "paint", 30)
    if fine:
        # The grille: upright bars in a heavy frame that stands proud, wider at the head.
        for x in np.linspace(-0.4, 0.4, 9 if whole_(fine) else 7):
            b.box((0.05, 0.06, 0.5), (x, NOSE + 0.03, 1.41), fine, bevel=0.015)
        b.box((1.1, 0.09, 0.09), (0, NOSE + 0.03, 1.68), fine)
        b.box((1.08, 0.09, 0.12), (0, NOSE + 0.03, 1.12), fine)
        for s in (-1, 1):
            b.box((0.1, 0.09, 0.6), (s * 0.5, NOSE + 0.03, 1.4), fine)
    if whole_(fine):
        for s in (-1, 1):
            # Louvres in a pressed panel, and the catches of the lid.
            for k in range(7):
                b.box((0.05, 0.095, 0.11), (s * (0.765 - 0.017 * k), 2.3 + k * 0.105, 1.68), fine, "dark", 0.015, turned(2, s * 11))
            b.box((0.03, 0.8, 0.025), (s * 0.71, 2.62, 1.78), fine, bevel=0.008, turn=turned(2, s * 11))
            b.box((0.03, 0.8, 0.025), (s * 0.71, 2.62, 1.58), fine, bevel=0.008, turn=turned(2, s * 11))
            b.box((0.07, 0.05, 0.08), (s * 0.62, 2.95, 1.62), fine, "steel", 0.015)
        b.box((0.05, 1.0, 0.03), (0, 2.6, 1.985), fine, bevel=0.012, turn=turned(0, -8))


def whole_(fine):
    return fine == WHOLE


def guard(outline, x0, x1, fine, lip=0.07):
    """A pressed mudguard along an outline in (y, z), its outer edge turned down."""
    b = Metres()
    o = np.asarray(outline, float)
    way = np.gradient(o, axis=0)
    way = np.stack([way[:, 1], -way[:, 0]], -1) / np.linalg.norm(way, axis=1)[:, None]
    way *= np.sign(way[:, 1:].sum()) or 1
    steps = [(x0, 0.02), (x1 - 0.1, 0), (x1 - 0.025, -0.02), (x1, -0.05), (x1, -lip - 0.04)] if fine == WHOLE else [
        (x0, 0.015), (x1 - 0.06, 0), (x1, -0.04), (x1, -lip - 0.04)] if fine else [(x0, 0), (x1, -0.01), (x1, -lip - 0.05)]
    rows = np.array([[[x, *(p + w * d)] for x, d in steps] for p, w in zip(o, way)])
    b.loft(rows if o[0, 0] < o[-1, 0] else rows[::-1], crease=50)
    # The pictures from ahead and behind show what stands before it.
    n = b.get("n").mean(1)
    b.rows["chart"] = [np.where(np.abs(n[:, 0]) > 0.7, "side", "top")]
    return b


def lamp(b, at, r, fine):
    n = 20 if fine == WHOLE else 9 if fine else 6
    shell = [(0.55 * r, -1.0 * r), (0.95 * r, -0.4 * r), (1.08 * r, 0.25 * r), (0.9 * r, 0.32 * r)]
    b.round(shell if fine else shell[1:3], n, at, AHEAD, chart="olive")
    b.round([(0.9 * r, 0.22 * r), (0.5 * r, 0.42 * r), (0, 0.5 * r)] if fine == WHOLE else [(1.0 * r, 0.25 * r), (0, 0.45 * r)], n, at, AHEAD, "lamp", chart="front")


def chassis(b, lid, fine):
    whole = fine == WHOLE
    for s in (-1, 1):
        b.box((0.09, 6.75, 0.24), (s * 0.41, 0.0, 0.98), fine, "dark")
    for y in AXLES:
        b.box((1.7, 0.14, 0.14), (0, y, R), fine, "dark")
        if fine:
            b.round([(0, -0.24), (0.24, -0.1), (0.24, 0.1), (0, 0.24)], 8, (0, y, R), AHEAD, "dark")
    side = Metres()
    f = [(1.45, 0.7), (1.56, 0.92), (1.74, 1.27), (1.86, 1.43), (2.02, 1.52), (2.2, 1.55), (3.06, 1.52), (3.2, 1.49), (3.26, 1.44), (3.28, 1.39)]
    side.take(guard(f if fine else [f[k] for k in (0, 2, 4, 5, 7, 9)], 0.57, 1.22, fine))
    r = [(-3.46, 0.78), (-3.42, 1.05), (-3.25, 1.35), (-3.0, 1.53), (-2.75, 1.58), (-0.72, 1.58), (-0.45, 1.5), (-0.25, 1.28)]
    side.take(guard(r if fine else [r[k] for k in (0, 2, 4, 5, 7)], 0.5, 1.22, fine, 0.1))
    # The plate under the front mudguard, with the headlamp set back in it.
    side.box((0.60, 0.05, 0.42), (0.92, 3.1, 1.24), fine, chart="front")
    lamp(side, (0.86, 3.16, 1.23), 0.125, fine)
    if fine:
        side.box((0.09, 0.05, 0.07), (1.13, 3.14, 1.29), fine, "red", 0.02, chart="front")
        side.box((0.14, 0.05, 0.1), (1.12, -3.47, 0.98), fine, "red", 0.02, chart="rear")
        # The flap behind the last wheel.
    side.box((0.42, 0.04, 0.34), (1.01, -3.45, 0.72), fine, "dark", chart="black")
    # Two steps under the door, in a shaped skirt.
    side.box((0.34, 0.68, 0.4), (0.8, 1.44, 0.96), fine, taper=(1, 1))
    side.box((0.3, 0.62, 0.05), (1.02, 1.4, 0.74), fine)
    if fine:
        side.box((0.16, 0.62, 0.045), (0.98, 1.4, 0.96), fine)
    if whole:
        for y in np.arange(-2.7, -0.7, 0.34):
            side.box((0.02, 0.03, 0.05), (1.22, y, 1.53), fine, "steel", 0.008)
    both(b, side)
    # The bumper stands well ahead of the grille, with its hooks above it.
    b.box((2.42, 0.12, 0.26), (0, 3.49, 1.02), fine, bevel=0.03)
    for s in (-1, 1):
        b.box((0.1, 0.4, 0.14), (s * 0.41, 3.25, 1.0), fine, "dark")
        if fine:
            hook = Metres()
            hook.solid(bake.tank.ring(0.075, 0.026, 9 if whole else 5), "steel", (s * 0.41, 3.45, 1.19), turned(2, 90), "iron")
            b.take(hook)
    if whole:
        for x in (-1.1, -0.75, -0.2, 0.2, 0.75, 1.1):
            b.box((0.06, 0.03, 0.06), (x, 3.555, 1.02), fine, "steel", 0.015)
    # The tail beam and its towing jaw.
    b.box((1.0, 0.1, 0.26), (0, -3.5, 0.98), fine)
    b.box((0.16, 0.28, 0.14), (0, -3.66, 0.98), fine, "steel", chart="iron")
    # The deck over the rear wheels and the lower one behind the cab.
    b.box((1.12, 3.1, 0.12), (0, -1.85, 1.54), fine)
    b.box((2.1, 1.35, 0.08), (0, 0.32, 1.24), fine)
    if whole:
        for y in np.arange(-3.2, -0.7, 0.42):
            b.box((1.1, 0.035, 0.03), (0, y, 1.6), fine, bevel=0.01)
    # The lockers ahead of the turntable, each with pressed ribs.
    for x0, x1 in ((-1.12, -0.04), (0.04, 1.12)):
        b.box((x1 - x0, 0.62, 0.4), ((x0 + x1) / 2, -0.06, 1.48), fine)
        if whole:
            for z in (1.38, 1.48, 1.58):
                b.box((x1 - x0 + 0.03, 0.5, 0.025), ((x0 + x1) / 2, -0.06, z), fine, bevel=0.01)
            for x in (x0 + 0.25, x1 - 0.25):
                b.box((0.08, 0.66, 0.05), (x, -0.06, 1.66), fine, "steel", 0.015)
    # The fuel tank on the left with two straps, the battery box on the right.
    n = NEAR if fine == NEAR else fine
    drum = plan(0, 0.33, -0.24, 0.24, 0.09, n)[:, [1, 0]]
    b.loft([np.column_stack([0.87 + drum[:, 1], np.full(len(drum), y), 0.93 + drum[:, 0]]) for y in (-0.38, 0.92)][::-1], crease=50, wrap=True, ends=(True, True))
    for y in (-0.05, 0.6) if fine else ():
        b.loft([np.column_stack([0.87 + drum[:, 1] * 1.04, np.full(len(drum), y + d), 0.93 + drum[:, 0] * 1.05]) for d in (0.03, -0.03)], "steel", 50, True)
    if whole:
        b.round([(0.08, 0), (0.08, 0.05), (0, 0.06)], 12, (1.0, 0.75, 1.17), mat="steel")
    b.box((0.58, 0.78, 0.5), (-0.92, 0.1, 0.93), fine)
    if fine:
        b.box((0.4, 0.4, 0.2), (-0.92, 0.72, 0.86), fine)
    if whole:
        # Its lid is pressed in a cross.
        for t in (-32, 32):
            b.box((0.02, 0.8, 0.03), (-1.215, 0.1, 0.93), fine, bevel=0.008, turn=turned(0, t))
    # The spare wheel stands upright behind the cab.
    spare(b, fine)
    cab(b, fine)
    bonnet(b, lid, fine)
    mount(b, fine)


def spare(b, fine):
    n = 40 if fine == WHOLE else 12 if fine else 8
    at = (0, 0.82, 1.92)
    rings = [(0.2, -0.17), (0.56, -0.185), (R, -0.13), (R, 0.13), (0.56, 0.185)]
    b.round([(0, -0.1)] + rings if fine else [(0, -0.17), (R, -0.15), (R, 0.15)], n, at, AHEAD, "rubber", chart="tyre")
    b.box((0.05, 0.3, 1.05), (0.67, 0.82, 1.78), fine, "paint")
    b.box((0.05, 0.3, 1.05), (-0.67, 0.82, 1.78), fine, "paint")


def mount(b, fine):
    """The turntable and the housing of the laying gear."""
    whole = fine == WHOLE
    b.round([(0.62, 1.58), (0.62, 1.68), (0.56, 1.72), (0, 1.72)] if fine else [(0.6, 1.58), (0.58, 1.72), (0, 1.72)], 30 if whole else 12 if fine else 8, (0, -2.05, 0))
    side = [(-3.0, 1.72), (-1.3, 1.72), (-1.12, 1.82), (-1.35, 1.98), (-2.3, 2.02), (-2.7, 2.12), (-3.1, 2.12), (-3.16, 1.95)]
    b.slab(side, -0.6, 0.6, caps=False)
    for s in (-1, 1):
        plate = Metres()
        plate.slab(side, 0.585, 0.62)
        b.take(plate, mirror=s < 0)
        b.round([(0.12, -0.02), (0.12, 0.07), (0.05, 0.1), (0, 0.1)] if fine else [(0.12, 0.05), (0, 0.06)], 16 if whole else 8 if fine else 5,
                (s * 0.76, PIVOT[1], PIVOT[2]), OUT if s > 0 else OUT @ np.diag([1, -1, -1]), "steel", chart="iron")
    if fine:
        # The gunner's hand wheel at the left rear.
        b.box((0.3, 0.05, 0.05), (0.75, -3.05, 1.86), fine, "steel", chart="iron")
        ring = Metres()
        ring.solid(bake.tank.ring(0.12, 0.018, 12 if whole else 6), "steel", (0.9, -3.05, 1.86), turned(1, 90), "iron")
        b.take(ring)


# ---------------------------------------------------------------- the launcher

def launcher(fine):
    """The case and its forty tubes, lying level, the pivot at 0: x across, y toward the mouths, z up."""
    whole = fine == WHOLE
    b = Metres()
    foot, k = LOW - 0.11, 0.05
    o = [(WIDE, foot), (WIDE, TOP - k), (WIDE - k, TOP), (-WIDE + k, TOP), (-WIDE, TOP - k), (-WIDE, foot)][::-1]
    b.loft([[[x, y, z] for x, z in o] for y in (TAIL, LIP)], crease=20, wrap=True, ends=(True, False))
    b.box((2 * WIDE - 0.02, 0.02, TOP - foot - 0.02), (0, LIP - 0.12, (TOP + foot) / 2), fine, "dark", chart="black")
    # Its frame at the tail and its lip, and the pressed grooves along its sides.
    for y, w in ((LIP - 0.03, 0.07), (TAIL + 0.05, 0.11)):
        g = 0.03
        ring = [(x + np.sign(x) * g, z + (g if z > 0.4 else -g)) for x, z in o]
        b.loft([[[x, y + d, z] for x, z in ring] for d in (-w / 2, w / 2)], crease=20, wrap=True)
        if fine:
            for d in (-1, 1):
                rim = [[[x, y + d * w / 2, z] for x, z in q] for q in (o, ring)]
                b.loft(rim if d < 0 else rim[::-1], crease=20, wrap=True)
    for s in (-1, 1):
        if whole:
            for z in (0.24, 0.33, 0.42, 0.51, 0.6, 0.69):
                b.box((0.035, 1.72, 0.05), (s * WIDE, 0.48, z), fine, bevel=0.016)
        # The cradle's beam, deep at the pivot and thin toward the mouths, where the band round the tubes stands on it.
        beam = Metres()
        beam.slab([(-0.5, 0.06), (-0.42, -0.14), (-0.05, -0.14), (0.55, -0.02), (1.9, 0.04), (1.95, 0.1), (-0.5, 0.1)], 0.63, 0.72, chart="olive")
        b.take(beam, mirror=s < 0)
        if fine:
            arm = Metres()
            arm.box((0.05, 0.05, TOP - 0.05), (WIDE - 0.02, 1.95, TOP / 2 + 0.03), fine, "steel", chart="iron")
            b.take(arm, mirror=s < 0)
    if fine:
        b.box((2 * WIDE, 0.05, 0.04), (0, 1.95, TOP), fine, "steel", chart="iron")
        b.box((2 * WIDE, 0.05, 0.05), (0, 1.95, 0.08), fine, "steel", chart="iron")
    # The elevating ram's head under the middle.
    b.box((0.5, 0.5, 0.16), (0, 0.75, 0.01), fine, chart="olive")
    if whole:
        for x in (-0.62, -0.31, 0, 0.31, 0.62):
            b.box((0.03, 1.8, 0.02), (x, 0.48, TOP + 0.002), fine, bevel=0.008)
    n = 14 if whole else 7 if fine else 5
    for i in range(10):
        for j in range(4):
            at = np.array([(i - 4.5) * ACROSS, 0, LOW + j * UP])
            if fine or i in (0, 9) or j in (0, 3):
                b.round([(BORE, LIP - 0.13), (BORE, FRONT)], n, at, AHEAD, "tube", chart="tube" if whole else "pipe", start=0.3)
            if whole:
                b.round([(BORE, FRONT), (BORE - 0.012, FRONT + 0.004), (BORE - 0.014, FRONT - 0.3), (0, FRONT - 0.3)], n, at, AHEAD, "tube", chart="tube")
                # From behind each tube shows the rocket's nozzle.
                b.round([(BORE, -0.025), (BORE * 0.8, -0.035), (0.03, -0.02), (0, 0.02)], n, at + [0, TAIL, 0], AHEAD @ np.diag([1, -1, -1]), "steel")
            else:
                b.round([(BORE, FRONT), (0, FRONT - (0.2 if fine else 0.1))], n, at, AHEAD, "tube", 89, "bore", start=0.3)
    return b


def rocket(fine):
    """One rocket at the back of its tube with its flame behind it, along y. It stands inside the case until it flies."""
    b = Metres()
    n = 12 if fine == WHOLE else 5 if fine else 3
    b.round([(0.055, 0.5), (0.055, 1.15), (0.03, 1.4), (0, 1.45)] if fine else [(0.055, 0.5), (0.055, 1.1), (0, 1.45)], n, (0, 0, 0), AHEAD, "steel", 50, "iron")
    b.round([(0, -0.35), (0.045, 0.2), (0.05, 0.5)] if fine else [(0, -0.35), (0.05, 0.5)], n, (0, 0, 0), AHEAD, "lamp", 80, "flame")
    b.rows["ring"] = [np.full(len(r), -1) for r in b.rows["ring"]]
    return b


class Bore:
    """The mouth of a tube, the same picture for all forty."""
    auto, name, size = False, "bore", (30, 30)

    def place(self, p):
        q = p[..., [0, 2]] / SCALE - [0, LOW]
        i, j = np.round(q[..., 0].mean(1) / ACROSS - 0.5) + 0.5, np.round(q[..., 1].mean(1) / UP)
        q = q - np.stack([i * ACROSS, j * UP], -1)[:, None]
        return 15 + q / BORE * 14

    def paint(self, base):
        Y, X = np.mgrid[:30 * FINE, :30 * FINE] / FINE + 0.25 - 15
        r = np.hypot(X, Y) / 14
        c = np.tile(np.array([25, 22, 17.]), (*r.shape, 1))
        # The low side of the bore catches light a little way in.
        c = mix(c, [92, 80, 52], np.clip((r - 0.45) * 2.5, 0, 1) * np.clip(0.35 - Y / 14, 0, 1))
        return mix(c, base, np.clip((r - 0.79) * 14, 0, 1)), np.ones(r.shape, bool)


class Flame(Patch):
    """White hot by the nozzle, orange at its tip."""

    def place(self, p):
        q = p.reshape(-1, 3, 3)
        return np.stack([2 + (np.arange(3) * 5.0) + np.zeros((len(q), 1)), 2 + np.clip((q[..., 1] / SCALE + 0.35) / 0.85, 0, 1) * (self.size[1] - 4)], -1)

    def paint(self):
        k = np.linspace(0, 1, self.size[1] * FINE)[:, None] * np.ones(self.size[0] * FINE)
        c = mix(np.tile(np.array([238, 122, 34.]), (*k.shape, 1)), [255, 246, 206], k ** 0.7)
        return c, np.ones(k.shape, bool)


# ---------------------------------------------------------------- colour

OLIVE, SUN, DEEP = np.array([120, 115, 74.]), np.array([198, 188, 142.]), np.array([56, 50, 30.])
RUST, MUD, STEEL = np.array([128, 82, 46.]), np.array([128, 102, 68.]), np.array([104, 95, 76.])


def finish(mat, p, n, proud, free, low, olive=OLIVE, sun=SUN):
    """The colour of each place: its material, then shade, wear and dirt. `low` is its height over the stone."""
    c = np.broadcast_to(olive, (*mat.shape, 3)).copy()
    c = mix(c, sun, (noise3(p, 3.4, 1) - 0.5) * 0.7)
    c = mix(c, DEEP, (0.44 - noise3(p, 2.3, 2)) * 0.7)
    is_ = {m: mat == k for k, m in enumerate(MATS)}
    grain = 0.93 + 0.14 * noise3(p, 0.5, 3)
    plain = is_["paint"] | is_["hub"] | is_["tube"]
    c[is_["tube"]] = mix(c, sun, np.full(mat.shape, 0.3))[is_["tube"]]
    c[is_["steel"]] = STEEL
    c[is_["dark"]] = [40, 35, 25]
    c[is_["rubber"]] = [56, 56, 55]
    c = np.where(is_["rubber"][..., None], mix(c, MUD, 0.2 * noise3(p, 1.1, 4)), c)
    # Dusty glass, darker toward its foot, with a pale slant across it.
    band = np.clip(1 - np.abs(((p[..., 0] * 0.8 + p[..., 1] * 0.6 + p[..., 2] * 0.9) % 5.2) - 2.6) / 0.7, 0, 1)
    glass = mix(np.tile(np.array([62, 72, 72.]), (*mat.shape, 1)), [128, 134, 124], 0.15 + 0.55 * noise3(p, 1.6, 5) + 0.25 * band)
    c = np.where(is_["glass"][..., None], glass, c)
    c[is_["lamp"]] = [214, 206, 178]
    c = np.where(is_["lamp"][..., None], mix(c, [120, 116, 100], (0.12 - proud) * 3), c)
    c[is_["red"]] = [176, 44, 30]
    # Relief: what looks up is paler, what looks down is darker.
    solid = ~is_["glass"] & ~is_["lamp"]
    c = np.where((plain & (n[..., 2] > 0))[..., None], mix(c, sun, np.clip((n[..., 2] - 0.4) * 1.0, 0, 0.6) * 0.75), c)
    c = c * np.where(solid, 1 + 0.16 * np.clip(n[..., 2], -1, 0.3), 1)[..., None]
    c = c * (0.42 + 0.58 * np.clip(free, 0, 1) ** 0.75)[..., None]
    c = c * np.where(solid, grain, 1)[..., None]
    edge = np.clip((proud - 0.045) / 0.14, 0, 1) * (0.55 + 0.45 * noise3(p, 0.8, 6))
    c = np.where((plain | is_["steel"])[..., None], mix(c, sun * 1.08, edge * 0.8), c)
    c = np.where(is_["rubber"][..., None], mix(c, [150, 138, 116], np.clip((proud - 0.03) / 0.1, 0, 1) * 0.65), c)
    c = np.where(solid[..., None], mix(c, DEEP * 0.7, np.clip((-proud - 0.04) / 0.2, 0, 1) * 0.6), c)
    chip = np.clip(noise3(p, 0.42, 7) * noise3(p, 2.6, 8) - 0.56, 0, 1) * 2.5
    c = np.where(plain[..., None], mix(c, RUST, chip), c)
    # Road dirt climbs the sides.
    return np.where(solid[..., None], mix(c, MUD * 0.95, np.clip((5.6 - low) / 5, 0, 1) * (0.2 + 0.5 * noise3(p, 1.4, 9))), c)


# ---------------------------------------------------------------- movement

ROWS = {"march": (1, 24), "strike": (25, 60), "fall": (85, 30), "idle": (115, 24)}


def spin(axis, degrees, about=(0, 0, 0), move=(0, 0, 0)):
    """A turn about a place, then a move, as four rows of four."""
    m = np.eye(4)
    m[:3, :3] = turned(axis, degrees)
    m[:3, 3] = np.asarray(about, float) - m[:3, :3] @ about + move
    return m


def ease(t, a, b):
    k = np.clip((t - a) / (b - a), 0, 1)
    return k * k * (3 - 2 * k)


def sway(t, beat, decay):
    """A knock that swings out and dies away, 0 before it."""
    return np.where(t > 0, np.sin(math.tau * beat * np.maximum(t, 0)) * np.exp(-decay * np.maximum(t, 0)), 0)


def tube(k):
    """Where the k-th rocket stands in its tube, in the pose of rest."""
    i, j = FIRED[k]
    return PIVOT + turned(0, RISE) @ [(i - 4.5) * ACROSS, 0, LOW + j * UP]


def poses():
    """Every bone in every row, in map units from the ground up. Row 0 is the model as it was built."""
    out = np.tile(np.eye(4), (ROWS["idle"][0] + ROWS["idle"][1], HOOD + 1, 1, 1))
    low = STONE * np.array([0, 0, 1])
    pivot, seat = PIVOT * SCALE + low, np.array([0, -1.0, 0.9]) * SCALE + low  # the truck rocks about its springs
    aim, hinge = turned(0, RISE) @ [0, 1, 0], HINGE * SCALE + low

    def put(row, truck, raised, flown=None, mount=None):
        out[row, TRUCK] = out[row, HOOD] = truck
        out[row, TUBES] = (truck if mount is None else truck @ mount) @ spin(0, raised, pivot)
        for k in range(SALVO):
            far, size = (0, 1) if flown is None else flown[k]
            m = np.eye(4)
            home = tube(k) * SCALE + low
            # In the air it is as long and stout as it really is, with its flame; in its tube it has to be shorter.
            grown = min(far / 12, 1)
            m[:3, :3] = (np.eye(3) * (1 + 0.5 * grown) + 0.5 * grown * np.outer(aim, aim)) * size
            m[:3, 3] = home - m[:3, :3] @ home + aim * far
            out[row, ROCKET + k] = out[row, TUBES] @ m

    first, count = ROWS["march"]
    for i in range(count):
        t = i / count
        # The tubes lie down for the road; the truck nods and rolls a little on its springs.
        lift = 0.35 * math.sin(math.tau * t) * 0.5
        put(first + i, spin(0, 0.7 * math.sin(math.tau * t + 0.6), seat, [0, 0, lift]) @ spin(1, 0.6 * math.sin(math.tau * t), seat), LEVEL - RISE)

    first, count = ROWS["strike"]
    release = [0.35 + 0.052 * k for k in range(SALVO)]
    # The board blends in the loaded rack from 90% of the clip. Leave a row to put the unseen rounds back first.
    last = math.floor(0.9 * (count - 1)) - 1
    for i in range(count):
        t = i / (count - 1)
        # The tubes are laid a little higher, held, and come back down once the last has gone.
        laid = 5 * ease(t, 0.02, 0.22) - 1.1 * sway(t - 0.2, 5, 14) - 5 * ease(t, 0.9, 1)
        nod = side = back = 0.0
        flown = []
        for k, at in enumerate(release):
            nod += 1.9 * sway(t - at, 3.1, 6.5)
            side += (1.2 if FIRED[k][0] > 4 else -1.2) * sway(t - at, 2.6, 6.5)
            back -= 0.45 * sway(t - at, 3.1, 8)
            # Give the last rounds a shorter flight without moving the release or recoil.
            gone = max(0, t - at) * max(1, 0.18 / (last / (count - 1) - at))
            far = min(11 * gone / 0.05 * (0.55 + gone / 0.12), 62)
            flown.append((far, 1 - ease(gone, 0.13, 0.18)) if i <= last else (0, 0))
        calm = 1 - ease(t, 0.92, 1)
        if i == count - 1:
            flown = None
        put(first + i, spin(0, nod * calm, seat, [0, back * calm, 0]) @ spin(1, side * calm, seat), laid, flown)

    first, count = ROWS["fall"]
    for i in range(count):
        t = i / (count - 1)
        # The blast lifts the whole truck. The front right tyre bursts on landing. The rack drops about its own bearings,
        # with a short rebound, while the bonnet springs open on the hinge under the windscreen.
        jump = 1.12 * math.sin(math.pi * min(t / 0.24, 1))
        flat = ease(t, 0.12, 0.36)
        heel = 3 * ease(t, 0, 0.1) - 16 * flat + 1.3 * sway(t - 0.36, 3, 7)
        nose = 2.5 * ease(t, 0, 0.1) - 5.75 * flat + 0.9 * sway(t - 0.36, 3, 7)
        truck = spin(0, nose, seat, [0, 0, jump - 0.35 * flat]) @ spin(1, heel, seat)
        # The bent mount slews to the right as the rack drops. Keep all ten rounds in their tubes.
        mount = spin(2, 65 * ease(t, 0.06, 0.48), pivot) @ spin(1, -6 * flat, pivot)
        put(first + i, truck, 4 * ease(t, 0, 0.1) - 52 * ease(t, 0.1, 0.41) + 3 * sway(t - 0.41, 3, 8), mount=mount)
        lid = 79 * ease(t, 0, 0.17) - 11 * ease(t, 0.17, 0.34) + 4 * sway(t - 0.34, 3, 7)
        out[first + i, HOOD] = truck @ spin(0, lid, hinge)
        for k in range(6):
            hub = np.array([TRACK * (1, -1)[k % 2], AXLES[k // 2], R]) * SCALE + low
            # The wheels follow their axles in the air. On landing the springs take up the difference in height.
            at = truck[:3, :3] @ hub + truck[:3, 3]
            # The burst wheel folds nearly flat under the cab. Allow for the width of the tyre as it comes down.
            bend = 84 * flat if k == BURST else 0
            wheel = spin(1, -bend)
            height = HALF * abs(wheel[2, 0]) + R * wheel[2, 2]
            ground = low[2] + height * SCALE
            at[2] = max(ground, at[2] + flat * (ground - at[2]))
            wheel[:3, 3] = at - wheel[:3, :3] @ hub
            out[first + i, ROLLS + k] = wheel

    first, count = ROWS["idle"]
    for i in range(count):
        t = math.tau * i / count
        # The engine shakes it a little while the crew keeps laying the tubes.
        put(first + i, spin(1, 0.16 * math.sin(3 * t), seat) @ spin(0, 0.1 * math.sin(2 * t + 1), seat), 1.3 * math.sin(t) + 0.5 * math.sin(2 * t))
    return out[:, :, :3].astype("<f4")


LEVEL = 3  # the tubes' rise on the road


def rolling(axles, track, r, scale, first):
    """What the board needs to turn the wheels by the ground they cover: each one's bone, its middle and its radius."""
    at = [(x * track, y) for y in axles for x in (1, -1)]
    return {"wheels": [{"bone": first + k, "axle": [round(x * scale, 3), round(y * scale, 3), round(r * scale + STONE, 3)], "radius": round(r * scale, 3)} for k, (x, y) in enumerate(at)]}


def clips():
    out = {k: {"first": a, "count": n} for k, (a, n) in ROWS.items()}
    out["march"] |= {"loop": True, "seconds": 0.8, "stride": round(math.tau * R * SCALE, 3)}
    out["strike"] |= {"hit": 0.35, "seconds": 1.0}
    out["fall"] |= {"seconds": 0.7}
    out["idle"] |= {"loop": True, "seconds": 7.0}
    return out


# ---------------------------------------------------------------- the whole

def charts():
    x, y, z = np.eye(3)
    s = SCALE

    def flat(name, u, v, w, low, high, dots, **more):
        return Flat(name, u, v, w, np.array(low) * s, np.array(high) * s, dots / s, **more)
    truck = [flat("side", y, -z, x, (-3.72, -2.75), (3.72, -0.55), 84, both=True), flat("top", y, x, z, (-3.72, -1.34), (3.72, 1.34), 74),
             flat("front", -x, -z, y, (-1.34, -2.75), (1.34, -0.5), 84), flat("rear", x, -z, -y, (-1.34, -2.5), (1.34, -0.5), 50)]
    tubes = [flat("case side", y, -z, x, (-0.65, -0.95), (2.5, 0.2), 84, both=True), flat("case top", y, x, z, (-0.65, -0.95), (2.5, 0.95), 74),
             flat("case foot", y, x, -z, (-0.65, -0.95), (2.5, 0.95), 30), flat("case rear", x, -z, -y, (-0.95, -0.95), (0.95, 0.2), 84),
             flat("case front", -x, -z, y, (-0.95, -0.95), (0.95, 0.2), 40)]
    wheel = [flat("disc", y, -z, x, (-R - 0.02, -R - 0.02), (R + 0.02, R + 0.02), 110, both=True), Tread("tread", 8, HALF * s, (90, 46))]
    plain = [Patch("olive", "paint", (100, 100)), Patch("pipe", "tube", (70, 50)), Patch("iron", "steel", (40, 40)), Patch("black", "dark", (24, 24)),
             Patch("tyre", "rubber", (60, 60))]
    return truck, tubes, wheel, plain, [Bore()], [Flame("flame", "lamp", (16, 30))]


def vehicle(fine, sets):
    truck, tubes, wheel, plain, bore, flame = sets
    frame, lid, load, one, fire = Metres(), Metres(), launcher(fine).grown(), bake.tyre(fine, R * SCALE, HALF * SCALE, [(a * SCALE, c * SCALE) for a, c in HUB], 18), rocket(fine).grown()
    chassis(frame, lid, fine)
    frame.grown()
    if fine != WHOLE:
        lid.grown().lay(truck + plain)
        frame.lay(truck + plain)
        load.lay(tubes + plain + bore)
        one.lay(wheel)
        fire.lay(plain + flame)
    b = Body()
    lean = turned(0, RISE)
    b.take(frame, bone=TRUCK)
    if fine != WHOLE:
        b.take(lid, bone=HOOD)
    b.take(load, PIVOT * SCALE, lean, bone=TUBES)
    for k in range(SALVO) if fine != WHOLE else ():
        b.take(fire, tube(k) * SCALE, lean, bone=ROCKET + k)
    for k, y in enumerate(AXLES):
        for s in (0, 1):
            w = Body()
            w.take(one, np.array([TRACK, y, R]) * SCALE, bone=ROLLS + 2 * k + s, ring=1 + 2 * k + s)
            b.take(w, mirror=bool(s))
    return b, frame, load, one


def build():
    sets = charts()
    truck, tubes, wheel, plain, bore, flame = sets
    every = sum(sets, [])
    print(f"sheet {bake.stack(every, SIZE, 256):.0%} full")
    whole, frame, load, one = vehicle(WHOLE, sets)
    solid = whole.get("p")
    lean = turned(0, RISE)

    def truck_paint(mat, p, n, proud, free, uv):
        return finish(mat, p, n, proud, free, p[..., 2])

    def case_paint(mat, p, n, proud, free, uv):
        return finish(mat, p, n @ lean.T, proud, free, np.full(mat.shape, 9.0))

    def wheel_paint(mat, p, n, proud, free, uv):
        return finish(mat, p, n * [1, 0, 0], proud, free, np.full(mat.shape, 4.6))

    here, flat = (np.eye(3), np.zeros(3)), np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]], float)
    up = one.get("p") @ flat.T
    jobs = {c.name: (frame, truck_paint, solid, here) for c in truck}
    jobs |= {c.name: (load, case_paint, solid, (lean, PIVOT * SCALE)) for c in tubes}
    # A wheel is shaded lying on its side, so that its shade is the same all the way round.
    jobs |= {c.name: (one, wheel_paint, up, (flat, np.zeros(3))) for c in wheel}
    jobs |= {c.name: (None, case_paint, solid, here) for c in plain}
    jobs["bore"], jobs["flame"] = (lambda: bore[0].paint(SUN * 0.9)), flame[0].paint
    stone = np.asarray(bake.Image.open(bake.tank.KEPT / "stone.png").convert("RGB"), float)
    picture = bake.sheet(every, SIZE, stone, jobs)
    bodies = [vehicle(fine, sets)[0] for fine in (NEAR, FAR)]
    copies = [bake.level(k, b, every, SIZE, True) for k, b in enumerate(bodies)]
    move = poses()
    manifest = {"base": {"high": 2.772, "radius": 20.0, "rest": -0.8}, "bones": move.shape[1], "poses": len(move), "format": 1, "clips": clips(), "gait": rolling(AXLES, TRACK, R, SCALE, ROLLS)}
    files = bake.pack("rockets", copies, picture, move, manifest, SIZE, QUALITY)
    sizes.report("rockets", json.loads(PARTS.read_text())["rockets"], json.loads(files["manifest.json"]), files)
    return files


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--out", type=Path, default=PACK)
    ask = ask.parse_args()
    bake.write(build(), ask.out, ask.check)


if __name__ == "__main__":
    main()
