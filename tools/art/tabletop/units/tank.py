#!/usr/bin/env python3
"""Build the 3D map's Tank: `assets/tabletop/unit-tank/`.

    python3 tools/art/tabletop/units/tank.py             write the pack
    python3 tools/art/tabletop/units/tank.py --check     rebuild it in memory and compare it with the pack
    python3 tools/art/tabletop/units/tank.py --out DIR   write it somewhere else

An M4A1 with the 75 mm gun, the cast and rounded one of its family, as on the unit's painting. `tank-parts.json` has the published
sizes and where they come from, and each build is held against them. Needs NumPy and Pillow. No picture is read but the stone's.
`tracked.py` has the belt, the movement and the paint.
"""
import math
import sys

import numpy as np

import tracked as T
from bake import AHEAD, NEAR, OUT, WHOLE, mix, noise3, turned
from tracked import GUN, HATCH, HULL, TURRET, Part, both, rod

NAME = "tank"
SIZE, QUALITY = (1024, 1024), 88
M = Part.metre = 6.0  # map units to a metre

BOGIES = (1.44, 0.0, -1.44)
WHEELS = [b + d for b in BOGIES for d in (0.41, -0.41)]
WHEEL_R, WHEEL_Z = 0.254, 0.30
SPROCKET, SPROCKET_R = (2.30, 0.74), 0.30
IDLER, IDLER_R = (-2.33, 0.60), 0.28
ROLLER_R, ROLLER_Z = 0.075, 0.90
TRACK, WHEEL_X = (0.845, 1.265), 1.13
RING_Y, RING_Z = 0.22, 1.90  # the turret's middle, and its foot
FIRE = 2.17
MUZZLE = 2.92


# ---------------------------------------------------------------- hull

# The casting from tail to nose: y, half its width, its foot, its top, how square its shoulders are.
CAST = np.array([(-2.88, 1.12, 1.06, 1.36, 2.8), (-2.80, 1.22, 1.04, 1.52, 3.2), (-2.62, 1.29, 1.03, 1.66, 3.8), (-1.70, 1.31, 1.02, 1.82, 4.4),
                 (-0.90, 1.31, 1.02, 1.90, 4.6), (1.02, 1.31, 1.02, 1.90, 4.4), (1.32, 1.31, 1.02, 1.82, 4.0), (1.70, 1.28, 1.02, 1.65, 3.4),
                 (2.12, 1.20, 1.02, 1.46, 3.2), (2.42, 1.08, 1.02, 1.28, 3.0), (2.62, 0.98, 1.00, 1.09, 3.0)])


def cast(y):
    return [np.interp(y, CAST[:, 0], CAST[:, k]) for k in range(1, 5)]


def deck(x, y):
    """How high the casting is, and the turn that stands a part on it."""
    def z(x, y):
        w, foot, top, n = cast(y)
        return foot + (top - foot) * max(1 - (abs(x) / w) ** n, 0) ** (1 / n)
    e = 0.02
    n = np.array([(z(x - e, y) - z(x + e, y)) / (2 * e), (z(x, y - e) - z(x, y + e)) / (2 * e), 1.0])
    n /= np.linalg.norm(n)
    a = np.cross([0, 1, 0], n)
    a /= np.linalg.norm(a)
    return z(x, y), np.stack([a, np.cross(n, a), n], 1)


def on_deck(b, size, x, y, fine, rise=0.0, **more):
    z, turn = deck(x, y)
    b.box(size, np.array([x, y, z]) + turn @ [0, 0, size[2] / 2 - 0.015 + rise], fine, turn=turn, **more)


def hull(fine):
    b, whole = Part(), fine == WHOLE
    n = 24 if whole else 10 if fine else 6
    rows = CAST if fine else CAST[[0, 2, 5, 7, 9, 10]]
    if whole:
        y = np.unique(np.r_[CAST[:, 0], np.linspace(-2.88, 2.62, 47)])
        rows = np.column_stack([y, *(np.array([cast(q)[k] for q in y]) for k in range(4))])
    t = np.linspace(0, math.pi, 41 if whole else 15 if fine else 9)
    t = t if whole else t - 0.32 * np.sin(4 * t) / 4  # more corners at the shoulders
    c, s = np.cos(t[::-1]), np.sin(t[::-1])
    b.loft([np.column_stack([np.sign(c) * np.abs(c) ** (2 / q) * w, np.full(len(t), y), foot + (top - foot) * np.abs(s) ** (2 / q)])
            for y, w, foot, top, q in rows], crease=50, ends=(True, True))
    # The box between the tracks, and the rounded casting of the final drive across the nose.
    b.slab([(-2.62, 0.46), (2.20, 0.43), (2.30, 1.04), (-2.80, 1.04)], -0.82, 0.82)
    r, at = 0.42, (2.46, 0.853)
    a = np.radians(np.linspace(-120, 95, 25 if whole else 8 if fine else 5))
    nose = [(at[0] + (r + 0.04) * math.cos(q), at[1] + r * math.sin(q)) for q in a]
    b.loft([[(x, y, z) for x in (0.84, -0.84)] for y, z in nose], crease=50)
    for x, flip in ((0.84, 1), (-0.84, -1)):
        o = [(x, y, z) for y, z in nose] + [(x, 2.05, 1.2), (x, 2.05, 0.46)]
        b.mesh(o, [(0, k, k + 1)[::flip] for k in range(1, len(o) - 1)])
    # The guards over the drive wheels.
    side = Part()
    line = [(1.85, 1.16), (2.25, 1.20), (2.52, 1.14), (2.70, 1.00), (2.78, 0.84)]
    line = line if fine else line[::2]
    side.loft([[(0.84, y, z), (1.31, y, z)] for y, z in line], crease=50)
    side.loft([[(1.31, y, z - 0.02), (0.84, y, z - 0.02)] for y, z in line], "dark", 50, chart="inner")
    side.loft([[(1.31, y, z - 0.07), (1.31, y, z)] for y, z in line], crease=50, chart="side")
    # A lamp in its guard, a driver's hatch with its hood, a towing eye.
    z, turn = deck(0.90, 1.98)
    lamp = np.array([0.90, 1.98, z + 0.11])
    side.round([(0.05, -0.10), (0.095, -0.03), (0.10, 0.04)], n, lamp, AHEAD, crease=60, chart="olive")
    side.round([(0.10, 0.04), (0, 0.055)], n, lamp, AHEAD, "lamp", chart="lens")
    if fine:
        for x in (-0.13, 0.13):
            side.box((0.022, 0.07, 0.25), lamp + [x, 0.05, 0.01], fine, "paint", 0.006, chart="olive")
        side.box((0.28, 0.07, 0.022), lamp + [0, 0.05, 0.135], fine, "paint", 0.006, chart="olive")
    on_deck(side, (0.50, 0.42, 0.07), 0.52, 1.36, fine, bevel=0.03)
    if fine:
        on_deck(side, (0.22, 0.10, 0.10), 0.52, 1.50, fine, 0.05)
        side.box((0.07, 0.16, 0.16), (0.60, 2.88, 0.70), fine, "steel", chart="olive")
        for y in (0.95, -2.45):
            on_deck(side, (0.05, 0.14, 0.12), 1.06, y, fine, chart="olive")
    both(b, side)
    # The gunner's ball beside the driver, the right one; a siren outside the left lamp.
    z, turn = deck(-0.55, 1.86)
    b.round([(0.17, -0.06), (0.15, 0.05), (0.08, 0.11), (0, 0.13)][:: 1 if fine else 3], n, (-0.55, 1.90, z - 0.02), turned(0, 22) @ AHEAD, crease=60)
    rod(b, (-0.55, 1.98, z + 0.02), (-0.55, 2.30, z + 0.06), 0.028, 6 if fine else 4, "tube", "iron")
    if fine:
        b.round([(0.055, 0), (0.05, 0.05), (0, 0.06)], 9, (0, 1.36, deck(0, 1.36)[0]))
    # On the engine's deck: a chest at the right rear, two cans, a rolled sheet.
    b.box((0.66, 1.05, 0.40), (-0.88, -2.10, 1.94), fine, bevel=0.025)
    if fine:
        for y in (-2.42, -1.78):
            b.box((0.69, 0.06, 0.42), (-0.88, y, 1.945), fine, "wood", 0.006, chart="strap")
    for y in (-2.32, -2.02):
        b.box((0.17, 0.27, 0.42), (-0.36, y, 1.92), fine, bevel=0.03)
    b.round([(0, -0.62), (0.13, -0.60), (0.15, 0), (0.13, 0.60), (0, 0.62)][:: 1 if fine else 2] if fine else [(0.14, -0.6), (0.14, 0.6)], n,
            (0.40, -1.38, 2.0), OUT, "cloth", 60, "cloth")
    # The tail: its plate, and the two air cleaners.
    if fine:
        for x in (-0.62, 0.62):
            b.round([(0, -0.17), (0.13, -0.16), (0.13, 0.16), (0, 0.17)], 9, (x, -2.76, 0.86), crease=50)
        b.box((0.16, 0.14, 0.14), (0, -2.70, 0.62), fine, "steel", chart="iron")
    if not whole:
        return b
    # Only for the paint: grilles, seams, bolts, tools.
    for x in (0.55, -0.02):
        for k in range(11):
            on_deck(b, (0.42, 0.045, 0.03), x, -1.72 - 0.085 * k, fine, mat="dark", bevel=0.004)
    for x in (0.80, 0.27, -0.24):
        on_deck(b, (0.03, 1.10, 0.03), x, -2.14, fine, bevel=0.004)
    on_deck(b, (1.5, 0.42, 0.035), 0, -1.12, fine, bevel=0.01)
    for x in np.linspace(-0.6, 0.6, 9):
        on_deck(b, (0.10, 0.34, 0.03), x, -1.12, fine, 0.025, mat="dark", bevel=0.004)
    for x in (-0.92, 0.92):
        z, turn = deck(x, -1.05)
        b.round([(0.10, 0), (0.09, 0.03), (0, 0.035)], 16, (x, -1.05, z), turn)
    # Three castings bolted into the nose, and to the hull above.
    for x in (-0.30, 0.30):
        for q in np.radians(np.linspace(-60, 85, 12)):
            for d in (-0.035, 0.035):
                b.round([(0.022, 0), (0, 0.022)], 7, (x + d * 1.4, at[0] + (r + 0.05) * math.cos(q), at[1] + (r + 0.01) * math.sin(q)), turned(0, math.degrees(q)) @ AHEAD, "steel")
        b.loft([[(x + 0.012, y + 0.01, z + 0.01) for y, z in nose[2:]], [(x - 0.012, y + 0.01, z + 0.01) for y, z in nose[2:]]], "dark", 60)
    b.box((1.68, 0.07, 0.05), (0, 2.47, 1.285), fine, bevel=0.01)
    for x in np.linspace(-0.78, 0.78, 15):
        b.round([(0.026, 0), (0.02, 0.02), (0, 0.025)], 7, (x, 2.49, 1.31), mat="steel")
    d = Part()
    d.box((0.02, 4.6, 0.04), (1.312, -0.25, 1.09), fine, bevel=0.006)
    both(b, d)
    # A shovel and an axe on the left shoulder.
    for y, long in ((-0.55, 1.0), (0.4, 0.8)):
        z, turn = deck(1.12, y)
        b.box((0.045, long, 0.04), np.array([1.12, y, z]) + turn @ [0, 0, 0.02], fine, "wood", 0.01, turn)
        b.box((0.15, 0.20, 0.03), np.array([1.12, y + long / 2, z]) + turn @ [0, 0, 0.02], fine, "steel", 0.01, turn)
    return b


def bogies(fine):
    """The left side's three brackets, each with two springs behind its face, a skid on top, a roller at its rear and two arms."""
    b, whole = Part(), fine == WHOLE
    for y in BOGIES:
        face = [(y - 0.12, 0.42), (y + 0.12, 0.42), (y + 0.25, 0.66), (y + 0.25, 0.92), (y - 0.25, 0.92), (y - 0.25, 0.66)]
        b.slab(face, 0.82, 1.19)
        if not fine:
            continue
        b.box((0.30, 0.46, 0.045), (1.04, y + 0.02, 0.955), fine, "steel", chart="iron")
        b.box((0.10, 0.34, 0.06), (1.07, y - 0.34, 0.86), fine, turn=turned(0, 12))
        b.round([(ROLLER_R, -0.13), (ROLLER_R, 0.11), (0, 0.13)], 20 if whole else 8, (1.10, y - 0.50, ROLLER_Z), OUT, "steel", chart="iron")
        for s in (-1, 1):
            long, lean = math.hypot(0.36, 0.16), math.degrees(math.atan2(0.16, 0.36))
            b.box((0.10, long + 0.14, 0.12), (1.235, y + s * 0.22, 0.385), fine, turn=turned(0, -s * lean), bevel=0.03)
        if whole:
            for s in (-1, 0, 1):
                b.box((0.03, 0.04, 0.42), (1.20, y + s * 0.12, 0.70), fine, bevel=0.012, turn=turned(0, -s * 9))
            for s in (-1, 1):
                b.round([(0.03, 0), (0, 0.03)], 8, (1.19, y + s * 0.20, 0.87), OUT, "steel")
            b.round([(0.06, 0), (0.05, 0.03), (0, 0.035)], 14, (1.285, y, 0.45), OUT)
    return b


# ---------------------------------------------------------------- turret

DOME = [(0.93, 0.0), (0.985, 0.07), (1.0, 0.18), (0.985, 0.34), (0.93, 0.47), (0.83, 0.56), (0.66, 0.625), (0.40, 0.655), (0.0, 0.665)]


def dome(a, share, z):
    """The cast turret's outline, longer behind than ahead and a little square."""
    c, s = math.cos(a), math.sin(a)
    long = 1.34 if s < 0 else 1.02
    r = share * ((abs(c) / 1.02) ** 2.3 + (abs(s) / long) ** 2.3) ** (-1 / 2.3)
    return r * c, RING_Y + r * s, RING_Z + z + (0.10 * (-s) ** 3 * max(1 - z / 0.3, 0) if s < 0 else 0)


def roof(x, y):
    """How high the turret is at a place on its roof."""
    a = math.atan2(y - RING_Y, x)
    far = np.array([math.hypot(p[0], p[1] - RING_Y) for p in (dome(a, k, z) for k, z in DOME[2:])])
    return RING_Z + np.interp(math.hypot(x, y - RING_Y), far[::-1], [z for _, z in DOME[2:]][::-1])


CUPOLA = (-0.40, -0.10)


def turret(fine):
    b, whole = Part(), fine == WHOLE
    b.round([(0.92, RING_Z - 0.05), (0.90, RING_Z + 0.06)], 28 if whole else 14 if fine else 8, (0, RING_Y, 0))
    a = np.arange(56 if whole else 20 if fine else 11) * math.tau / (56 if whole else 20 if fine else 11)
    rows = DOME[:-1] if whole else [DOME[k] for k in (0, 2, 3, 4, 5, 6)] if fine else [DOME[k] for k in (0, 2, 4, 6)]
    ring = [[dome(q, k, z) for q in a] for k, z in rows]
    b.loft(ring, crease=70, wrap=True)
    top = np.array([*ring[-1], (0, RING_Y, RING_Z + DOME[-1][1])])
    b.mesh(top, [(k, (k + 1) % len(a), len(a)) for k in range(len(a))], crease=70)
    n = 24 if whole else 12 if fine else 7
    # The commander's cupola on the right, ringed with glass blocks; the loader's hatch on the left; the ventilator behind.
    x, y = CUPOLA
    z = 2.46
    rim = [(0.37, z), (0.36, z + 0.09), (0.32, z + 0.12), (0.31, z + 0.205), (0.335, z + 0.22), (0.325, z + 0.255), (0.24, z + 0.265)]
    b.round(rim if fine else [rim[k] for k in (0, 3, 5)] + [(0.24, z + 0.265)], n, (x, y, 0), crease=40)
    for k in range(6):
        t = turned(2, 90 + 60 * k)
        if fine:
            b.box((0.06, 0.17, 0.065), np.array([x, y, z + 0.165]) + t @ [0.30, 0, 0], fine, "dark", 0.01, t, chart="black")
    h = roof(0.42, 0.10)
    b.box((0.44, 0.34, 0.05), (0.42, 0.10, h + 0.012), fine, turn=turned(1, 9), bevel=0.015)
    if fine:
        b.round([(0.13, 0), (0.13, 0.05), (0.08, 0.075), (0, 0.08)], n, (0.05, -0.62, roof(0.05, -0.62) - 0.02), crease=40)
        b.box((0.16, 0.08, 0.10), (-0.36, 0.62, roof(-0.36, 0.62) + 0.03), fine, chart="olive")
        rod(b, (0.42, -0.72, 2.38), (0.44, -0.80, 3.35), 0.018, 4, "steel", "iron")
        for x, y in ((0.80, 0.62), (-0.80, 0.62), (0.72, -0.62), (-0.72, -0.62)):
            b.box((0.05, 0.11, 0.09), (x, y, roof(x, y) + 0.01), fine, chart="olive")
        # The pistol port on the left.
        b.box((0.08, 0.22, 0.18), (0.985, -0.18, 2.17), fine, bevel=0.03)
    if whole:
        b.box((0.025, 0.36, 0.02), (0.42, 0.10, h + 0.035), fine, "dark", 0.003, turned(1, 9))
        b.box((0.012, 0.10, 0.09), (1.03, -0.18, 2.17), fine, "steel", 0.004)
        for q in a:  # the cast seam round its foot
            p, r = dome(q, 0.994, 0.10), dome(q + math.tau / len(a), 0.994, 0.10)
            rod(b, p, r, 0.012, 5, "paint")
    return b


TUBE = [(0.175, 1.32), (0.155, 1.46), (0.118, 1.50), (0.100, 1.62), (0.090, 2.2), (0.078, 2.86), (0.082, 2.87), (0.080, MUZZLE)]


def gun(fine):
    b, whole = Part(), fine == WHOLE
    # The wide curved shield, rounded in height and at its ends.
    t = np.radians(np.linspace(-78, 78, 13 if whole else 6 if fine else 4))
    xs = [(-0.66, 0.66), (-0.60, 0.86), (0.0, 1.0), (0.60, 0.86), (0.66, 0.66)] if fine else [(-0.64, 0.8), (0.64, 0.8)]
    rows = [[(x, 1.00 + 0.38 * k * math.cos(q), FIRE + 0.28 * k * math.sin(q)) for q in t] for x, k in xs]
    b.loft(rows, crease=70)
    for row, flip in ((rows[-1], 1), (rows[0], -1)):
        b.mesh(row, [(0, k, k + 1)[::flip] for k in range(1, len(row) - 1)], crease=70)
    n = 24 if whole else 12 if fine else 7
    b.round(TUBE if fine else [TUBE[k] for k in (0, 2, 3, 5, 7)], n, (0, 0, FIRE), AHEAD, crease=40)
    b.round([(0.080, MUZZLE), (0.050, MUZZLE - 0.015), (0, MUZZLE - 0.03)][::1 if fine else 2], n, (0, 0, FIRE), AHEAD, "dark", chart="black")
    if fine:
        rod(b, (0.30, 1.28, FIRE + 0.02), (0.30, 1.48, FIRE + 0.02), 0.028, 5, "tube", "iron")
    if whole:
        for x in (-0.24, 0.24):
            for z in (-0.13, 0.13):
                b.round([(0.024, 0), (0, 0.02)], 8, (x, 1.35, FIRE + z), AHEAD, "steel")
        b.box((0.03, 0.03, 0.07), (-0.34, 1.35, FIRE + 0.02), fine, "dark", 0.004)
    return b


def hatch(fine):
    """The commander's lid, shut."""
    b, (x, y), z = Part(), CUPOLA, 2.725
    b.round([(0.24, z), (0.23, z + 0.02), (0, z + 0.03)], 24 if fine == WHOLE else 12 if fine else 7, (x, y, 0), crease=40, chart="ttop")
    if fine == WHOLE:
        b.box((0.018, 0.46, 0.012), (x, y, z + 0.028), fine, "dark", 0.002)
        b.box((0.12, 0.05, 0.03), (x + 0.12, y, z + 0.03), fine, "steel", 0.006)
    return b


# ---------------------------------------------------------------- what rolls

def road_wheel(fine):
    b, r = Part(), WHEEL_R
    n = 40 if fine == WHOLE else 14 if fine else 8
    b.round([(r, -0.115), (r, 0.10 if fine == WHOLE else 0.115)], n, turn=OUT, mat="rubber", chart="wheel" if fine == WHOLE else "rubber")
    if fine != WHOLE:
        b.round([(r, 0.115), (0.70 * r, 0.075), (0, 0.10)] if fine else [(r, 0.115), (0, 0.09)], n, turn=OUT, crease=70, mat="hub", chart="wheel")
        return b
    b.round([(r, 0.10), (0.96 * r, 0.115), (0.79 * r, 0.115)], n, turn=OUT, mat="rubber", chart="wheel")
    b.round([(0.79 * r, 0.12), (0.74 * r, 0.12), (0.70 * r, 0.06), (0.32 * r, 0.075), (0.28 * r, 0.12), (0, 0.13)], n, turn=OUT, mat="hub", crease=30, chart="wheel")
    for k in range(5):  # a pressed wheel with five ribs between its holes
        a = k * math.tau / 5
        rod(b, (0.075, 0.25 * r * math.cos(a), 0.25 * r * math.sin(a)), (0.075, 0.72 * r * math.cos(a), 0.72 * r * math.sin(a)), 0.022, 8, "hub", "wheel")
        a += math.tau / 10
        b.round([(0.030, 0), (0, 0.004)], 12, (0.071, 0.52 * r * math.cos(a), 0.52 * r * math.sin(a)), OUT, "dark", chart="wheel")
    return b


def idler(fine):
    b, r = Part(), IDLER_R
    n = 40 if fine == WHOLE else 14 if fine else 9
    b.round([(r, -0.12), (r, 0.12)], n, turn=OUT, mat="steel", chart="wheel2" if fine == WHOLE else "iron")
    if fine != WHOLE:
        b.round([(r, 0.12), (0.72 * r, 0.075), (0, 0.11)] if fine else [(r, 0.12), (0, 0.10)], n, turn=OUT, crease=70, mat="hub", chart="wheel2")
        return b
    b.round([(r, 0.12), (0.84 * r, 0.12), (0.80 * r, 0.06), (0.30 * r, 0.07), (0.26 * r, 0.12), (0, 0.13)], n, turn=OUT, mat="hub", crease=30, chart="wheel2")
    for k in range(6):
        a = k * math.tau / 6
        b.round([(0.044, 0), (0, 0.004)], 14, (0.066, 0.56 * r * math.cos(a), 0.56 * r * math.sin(a)), OUT, "dark", chart="wheel2")
    return b


def sprocket(fine):
    b, r, teeth = Part(), SPROCKET_R, 13
    n = 40 if fine == WHOLE else 13 if fine else 9
    b.round([(r - 0.03, -0.18), (r - 0.03, 0.10)], n, turn=OUT, mat="dark", chart="black")
    if fine:
        a = (np.arange(teeth * 4) + 0.5) * math.tau / teeth / 4
        far = np.where(np.isin(np.arange(teeth * 4) % 4, (1, 2)), r + 0.040, r - 0.025)
        rim = np.column_stack([np.full(len(a), 0.13), far * np.cos(a), far * np.sin(a)])
        b.mesh(np.concatenate([rim, [[0.13, 0, 0]]]), [(k, (k + 1) % len(a), len(a)) for k in range(len(a))], "hub", 60, "wheel3")
    else:
        b.round([(r + 0.015, 0.13), (0, 0.15)], n, turn=OUT, mat="hub", chart="wheel3")
    cap = [(0.46 * r, 0.13), (0.44 * r, 0.17), (0.24 * r, 0.19), (0.22 * r, 0.23), (0, 0.235)]
    if fine:
        b.round(cap if fine == WHOLE else [cap[0], cap[4]], n if fine == WHOLE else 8, turn=OUT, mat="hub", crease=40, chart="wheel3")
    if fine == WHOLE:
        for k in range(13):
            a = k * math.tau / 13
            b.round([(0.016, 0), (0, 0.018)], 6, (0.13, 0.76 * r * math.cos(a), 0.76 * r * math.sin(a)), OUT, "steel", chart="wheel3")
        for k in range(8):
            a = k * math.tau / 8
            b.round([(0.013, 0), (0, 0.016)], 6, (0.165, 0.35 * r * math.cos(a), 0.35 * r * math.sin(a)), OUT, "steel", chart="wheel3")
    return b


def belt():
    line = T.wrap([(*IDLER, IDLER_R), (*SPROCKET, SPROCKET_R)] + [(y, WHEEL_Z, WHEEL_R) for y in WHEELS])
    return T.Belt(T.rested(line, [(y - 0.50, ROLLER_Z + ROLLER_R) for y in BOGIES]), 76, 2, TRACK, 0.046, M)


# ---------------------------------------------------------------- colour

LOOK = {"paint": np.array([129, 121, 79.]), "sun": np.array([184, 176, 126.]), "deep": np.array([52, 48, 31.]), "steel": np.array([82, 74, 62.]),
        "gun": np.array([124, 119, 82.]), "mud": np.array([118, 94, 64.]), "worn": np.array([164, 152, 130.]), "bleach": 0.62, "wear": 0.7, "mud high": 5.6}
TONES = {"iron": ("steel", (40, 40), (84, 78, 62), 0.9), "olive": ("paint", (44, 44), (126, 121, 80), 0.95), "inner": ("dark", (32, 32), (38, 35, 26), 0.9),
         "black": ("dark", (20, 20), (28, 26, 22), 1), "lens": ("lamp", (16, 16), (214, 208, 186), 1), "rubber": ("rubber", (40, 24), (54, 50, 46), 0.9),
         "cloth": ("cloth", (64, 48), (126, 116, 84), 0.9), "strap": ("wood", (40, 24), (104, 78, 50), 0.8)}


def colours(p):
    """Olive drab, greener in some places than in others."""
    return mix(np.broadcast_to(LOOK["paint"], p.shape).copy(), [104, 110, 70], np.clip(noise3(p, 4.6, 51) * 1.8 - 0.7, 0, 1) * 0.55)


def charts():
    return {
        "hull": T.flats("", (-1.34, -2.94, 0.40), (1.34, 2.96, 2.18), (12, 13, 13, 10)),
        "bogies": T.flats("b", (0.80, -2.07, 0.20), (1.34, 2.05, 1.0), (15, 2, 5, 4)),
        "turret": T.flats("t", (-1.06, -1.16, 1.83), (1.06, 1.28, 2.78), (13, 15, 11, 10)),
        "gun": T.flats("g", (-0.68, 0.95, 1.86), (0.68, 2.95, 2.48), (12, 12, 14, 2)),
        "wheel": T.disc("wheel", WHEEL_R, 25), "idler": T.disc("wheel2", IDLER_R, 21), "sprocket": T.disc("wheel3", SPROCKET_R + 0.04, 21),
        "plain": T.patches(TONES),
        "belt": T.tread(LOOK, ((0.5, 0.09, 0.75), (0.28, 0.03, 0.3), (0.72, 0.03, 0.3)), lambda v: np.clip(1.3 - np.abs(np.abs(v - 0.5) - 0.42) * 30, 0, 1)),
    }


PARTS = {"hull": (hull, HULL, False), "bogies": (bogies, 0, True), "turret": (turret, TURRET, False), "gun": (gun, GUN, False), "hatch": (hatch, HATCH, False)}
SHARES = {"hatch": "turret"}
SHADED = {}
ROLLING = {"wheel": road_wheel, "idler": idler, "sprocket": sprocket}
PLACES = [("wheel", y, WHEEL_Z, WHEEL_R) for y in WHEELS] + [("idler", *IDLER, IDLER_R), ("sprocket", *SPROCKET, SPROCKET_R)]
BAR = ((0.10, 0.046), (0.90, 0.046))


def rig():
    middle = np.array([0, 0, 0.7]) * M
    ring_at, seat, hinge = np.array([0, RING_Y, RING_Z]) * M, np.array([0, 1.0, FIRE]) * M, np.array([CUPOLA[0], CUPOLA[1] - 0.24, 2.73]) * M

    def shot(t, back, spring):
        return T.tilt(2.3 * spring, 0, middle, (0, -0.5 * max(spring, 0), 0)), T.STILL, T.tilt(0, 0, seat, (0, -0.30 * M * back, 0)), T.STILL

    def loss(t):
        # Its ammunition goes up: the lid flies open, the turret jumps in its ring and settles askew, the hull sinks on one side.
        up, fall = math.sin(min(t / 0.45, 1) * math.pi), T.ease((t - 0.1) / 0.6)
        body = T.tilt(-0.9 * fall + 1.5 * up, 2.2 * fall, middle, (0, 0, 0.5 * up))
        spin = np.column_stack([turned(2, -11 * fall), ring_at + [0, 0, T.STONE] - turned(2, -11 * fall) @ (ring_at + [0, 0, T.STONE])])
        crown = T.then(T.tilt(3.0 * up + 4.0 * fall, -7.0 * fall, ring_at, (-0.5 * fall, -0.4 * fall, 2.6 * up + 0.7 * fall)), spin)
        return body, crown, T.tilt(-9.0 * T.ease((t - 0.2) / 0.5), 0, seat), T.tilt(112 * T.ease(t / 0.3), 0, hinge)
    return {"sprung": True, "drive": 0.6, "middle": middle, "shot": shot, "loss": loss}


def sizes(own, line):
    """What `tank-parts.json` lists, read off the shapes in metres."""
    def reach(name, axis):
        p = own[name].get("p").reshape(-1, 3) / M
        return p[:, axis].min(), p[:, axis].max()
    lower = [p for p in line.line / M if p[1] < WHEEL_Z - WHEEL_R + 0.012]
    return {"length": reach("hull", 1)[1] - reach("hull", 1)[0], "length with gun": reach("gun", 1)[1] - reach("hull", 1)[0], "width": 2 * CAST[:, 1].max(),
            "height": reach("hatch", 2)[1], "ground clearance": reach("hull", 2)[0], "middle to middle of tracks": sum(TRACK), "track width": TRACK[1] - TRACK[0],
            "shoe pitch": line.long / M / line.links, "track contact": max(p[0] for p in lower) - min(p[0] for p in lower), "road wheel": 2 * WHEEL_R,
            "between a bogie's wheels": WHEELS[0] - WHEELS[1], "between bogies": BOGIES[0] - BOGIES[1], "idler": 2 * IDLER_R, "drive wheel over its teeth": 2 * (SPROCKET_R + 0.04)}


if __name__ == "__main__":
    T.command(__doc__, sys.modules[__name__])
