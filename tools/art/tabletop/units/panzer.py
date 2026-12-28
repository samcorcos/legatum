#!/usr/bin/env python3
"""Build the 3D map's Panzer: `assets/tabletop/unit-panzer/`.

    python3 tools/art/tabletop/units/panzer.py             write the pack
    python3 tools/art/tabletop/units/panzer.py --check     rebuild it in memory and compare it with the pack
    python3 tools/art/tabletop/units/panzer.py --out DIR   write it somewhere else

A Panzer IV Ausf. H of 1943 with its spaced plates (Schuerzen), as on the unit's painting. `panzer-parts.json` has the published
sizes and where they come from, and each build is held against them. Needs NumPy and Pillow. No picture is read but the stone's.
`tracked.py` has the belt, the movement and the paint; `bake.py` lays the detailed shape's picture over the light ones.
"""
import math
import sys

import numpy as np

import tracked as T
from bake import AHEAD, NEAR, OUT, WHOLE, Flat, mix, noise3, turned
from tracked import GUN, HATCH, HULL, TURRET, Part, both, prism, rod

NAME = "panzer"
SIZE, QUALITY = (1024, 1024), 86
M = Part.metre = 5.95  # map units to a metre

WHEELS = [1.80 - 0.5 * k for k in range(8)]
WHEEL_R, WHEEL_Z = 0.235, 0.275
SPROCKET, SPROCKET_R = (2.33, 0.76), 0.375
IDLER, IDLER_R = (-2.32, 0.61), 0.32
ROLLERS, ROLLER_R, ROLLER_Z = (1.45, 0.45, -0.55, -1.50), 0.12, 1.00
TRACK = (1.03, 1.43)
WHEEL_X = 1.29
RING_Y = 0.12  # the turret's middle
FIRE = 1.96  # the bore's height
TRUNNION = (0, 0.95, FIRE)
MUZZLE = 4.10
SKIRT = 1.64
DECK = 0.10  # how much higher the guards and all on them sit than the numbers in `hull`
BOX_TOP = 1.70  # the superstructure's roof
ROOF = [2.35, 2.35, 2.38, 2.38, 2.29, 2.29, 2.38, 2.38]  # the turret's, at its eight corners


# ---------------------------------------------------------------- hull

def hull(fine):
    b, whole = Part(), fine == WHOLE
    n = 24 if whole else 10 if fine else 6
    # The tub between the tracks, and the nose: a steep plate below, a flat one above it.
    side = [(-2.72, 0.62), (-2.45, 0.38), (2.12, 0.38), (2.72, 0.66), (2.80, 1.10), (2.62, 1.22), (1.62, 1.34), (-2.80, 1.34)]
    b.slab(side, -0.93, 0.93)
    tub, b = b, Part()
    # The superstructure over the tracks, its front plate leaning back.
    box = Part()
    foot = [(-1.40, -0.98), (1.40, -0.98), (1.40, 1.50), (1.31, 1.62), (-1.31, 1.62), (-1.40, 1.50)]
    head = [(-1.36, -0.98), (1.36, -0.98), (1.36, 1.44), (1.27, 1.54), (-1.27, 1.54), (-1.36, 1.44)]
    box.loft(prism(foot, head, 1.14, BOX_TOP), crease=20, wrap=True, ends=(False, True))
    # The engine's deck behind: walls that lean in, a roof that falls toward the tail.
    foot = [(-1.18, -2.76), (1.18, -2.76), (1.18, -0.98), (-1.18, -0.98)]
    head = [(-0.98, -2.66), (0.98, -2.66), (0.98, -0.98), (-0.98, -0.98)]
    box.loft(prism(foot, head, 1.14, [1.52, 1.52, 1.66, 1.66]), crease=20, wrap=True, ends=(False, True))
    b.take(box)
    # The guards over the tracks, turned down at both ends.
    g = Part()
    line = [(-2.86, 0.86), (-2.74, 1.08), (-2.60, 1.13), (2.30, 1.13), (2.62, 1.08), (2.84, 0.94), (2.92, 0.78)]
    line = line if fine else [line[k] for k in (0, 2, 3, 6)]
    for x0, x1 in ((0.94, 1.45),):
        g.loft([[(x0, y, z), (x1, y, z)] for y, z in line], crease=50)
        g.loft([[(x1, y, z - 0.02), (x0, y, z - 0.02)] for y, z in line], "dark", 50, chart="inner")
        g.loft([[(x1, y, z - 0.05), (x1, y, z)] for y, z in line], crease=50, chart="side")
    # Air for the engine: a box with louvres on each side of its deck.
    g.box((0.30, 1.12, 0.36), (1.20, -1.86, 1.34), fine, taper=(1, 1))
    if whole:
        for k in range(7):
            g.box((0.30, 0.10, 0.03), (1.205, -1.42 - 0.145 * k, 1.53), fine, "dark", 0.005)
            g.box((0.03, 0.10, 0.24), (1.352, -1.42 - 0.145 * k, 1.35), fine, "dark", 0.005)
    both(b, g)
    # The driver's visor on the left, the gunner's ball on the right.
    b.box((0.44, 0.10, 0.16), (0.62, 1.61, 1.47), fine)
    if fine:
        b.box((0.34, 0.03, 0.04), (0.62, 1.665, 1.445), fine, "dark", 0.004)
    ball = [(0.20, 0), (0.18, 0.08), (0.11, 0.14), (0, 0.16)]
    b.round(ball if fine else ball[::3], n, (-0.60, 1.56, 1.44), AHEAD, crease=60)
    rod(b, (-0.60, 1.66, 1.45), (-0.60, 2.02, 1.47), 0.028, 6 if fine else 4, "tube", "gunmetal")
    # Hatches over the two men, spare links across the nose, a lamp on the left guard, towing eyes.
    for x in (-0.66, 0.66):
        b.box((0.52, 0.46, 0.045), (x, 1.12, 1.715), fine)
        if fine:
            b.box((0.44, 0.34, 0.04), (x * 0.78, 2.02, 1.205), fine, turn=turned(0, -6.3))
    if fine:
        tub.box((1.30, 0.07, 0.13), (0, 2.80, 0.90), fine, "steel", turn=turned(0, 8))
        side = Part()
        side.box((0.09, 0.22, 0.24), (0.78, 2.82, 0.70), fine, "steel")
        both(tub, side)
    for x in (1.20,):
        lamp = [(0.05, -0.16), (0.10, -0.06), (0.115, 0.06)]
        b.round(lamp, n, (x, 2.18, 1.33), AHEAD, crease=60, chart="olive")
        b.round([(0.115, 0.06), (0, 0.075)], n, (x, 2.18, 1.33), AHEAD, "lamp", chart="lens")
        b.box((0.05, 0.06, 0.14), (x, 2.14, 1.19), fine, chart="olive")
    # The silencer across the tail, and the idlers' housings.
    drum = [(0, -0.62), (0.15, -0.60), (0.165, -0.55), (0.165, 0.55), (0.15, 0.60), (0, 0.62)]
    b.round(drum if fine else [drum[k] for k in (0, 1, 4, 5)], n, (0.12, -2.93 + 0.17, 0.98), OUT, "steel", 50, "rust")
    if fine:
        rod(b, (0.62, -2.80, 1.08), (0.62, -2.90, 1.30), 0.05, 7, "steel", "rust")
        b.box((1.7, 0.10, 0.30), (0, -2.74, 0.72), fine)
    if fine:
        rod(b, (1.30, -2.52, 1.12), (1.30, -2.56, 2.60), 0.014 if whole else 0.02, 4, "steel", "gunmetal")
    if not whole:
        tub.take(b, (0, 0, DECK * M))
        return tub
    # Only for the paint: grilles, seams, bolts, tools.
    for x in (-0.48, 0.48):
        b.box((0.80, 1.12, 0.03), (x, -1.86, 1.602), fine, turn=turned(0, 4.8))
        for k in range(8):
            b.box((0.66, 0.055, 0.03), (x, -1.42 - 0.125 * k, 1.63 - 0.0105 * k), fine, "dark", 0.004, turned(0, 4.8))
        for y in (-2.32, -1.40):
            b.box((0.10, 0.05, 0.05), (x + 0.3, y, 1.645), fine, "steel")
    b.box((0.02, 1.62, 0.03), (0, -1.82, 1.604), fine, "dark", 0.003, turned(0, 4.8))
    for x in np.linspace(-0.8, 0.8, 9):
        b.round([(0.022, 0), (0.016, 0.018), (0, 0.02)], 8, (x, 2.55, 1.145), mat="steel")
    for x in np.linspace(-1.2, 1.2, 9):
        for z in (1.22, 1.64):
            b.round([(0.022, 0), (0, 0.02)], 8, (x, 1.60 - (z - 1.18) * 0.14, z), AHEAD, "steel")
    d = Part()
    for y in np.linspace(-0.8, 1.4, 11):
        d.round([(0.020, 0), (0, 0.018)], 8, (1.39 - 0.02, y, 1.62), OUT, "steel")
    d.box((0.02, 0.02, 0.5), (1.385, 0.28, 1.42), fine, "dark", 0.003)
    for y in np.arange(-2.4, 2.4, 0.4):
        d.box((0.46, 0.02, 0.016), (1.20, y, 1.135), fine, bevel=0.004)
    # Shovel, jack block, wire cutter and crowbar on the guards.
    d.box((0.05, 1.05, 0.04), (1.42 - 0.03, -0.1, 1.17), fine, "wood", 0.01)
    d.box((0.10, 0.22, 0.03), (1.39, 0.52, 1.17), fine, "steel", 0.01)
    both(b, d)
    b.box((0.02, 0.8, 0.02), (0, 2.1, 1.20), fine, "dark", 0.004, turned(0, -6.3))
    tub.take(b, (0, 0, DECK * M))
    return tub


def skirts(fine):
    """The left side's six plates on their rail, from the guard over the drive wheel to the idler."""
    b = Part()
    ends = np.linspace(-2.45, 2.13, 7)
    foot, top = 0.54, 1.68
    for k, (y0, y1) in enumerate(zip(ends, ends[1:])):
        plate = [(y0 - 0.02, foot), (y1 + 0.02, foot), (y1 + 0.02, top), (y0 - 0.02, top)]
        if k == 0:
            plate = [(y0 + 0.30, foot), (y1 + 0.02, foot), (y1 + 0.02, top), (y0, top), (y0, 0.95)]
        if k == 5:
            plate = [(y0 - 0.02, foot), (y1 - 0.34, foot), (y1, 0.98), (y1, top), (y0 - 0.02, top)]
        out = SKIRT - 0.012 + 0.018 * (k % 2)
        lean = (0.010, -0.008, 0.014, -0.004, 0.008, 0.012)[k]
        if fine:
            s = Part()
            s.slab(plate, out - 0.02, out, chart="skirt")
            p = s.get("p")
            p[..., 0] += lean * M * (top * M - p[..., 2]) / M
            inner = s.get("n")[:, 0, 0] < -0.9
            s.rows["chart"] = [np.where(inner, "inner", s.get("chart"))]
            s.rows["p"] = [p]
            b.take(s)
        else:
            o = np.array(plate)
            for x, c, flip in ((out, "skirt", 1), (out - 0.02, "inner", -1)):
                b.mesh(np.column_stack([np.full(len(o), x), o]), [(0, i, i + 1)[::flip] for i in range(1, len(o) - 1)], chart=c)
    # The rail it hangs on, held off the hull by five arms.
    b.box((0.05, 4.62, 0.045), (SKIRT - 0.06, -0.15, 1.695), fine, "paint", 0.01, chart="olive")
    if fine:
        for y in (-2.1, -0.1, 1.75):
            b.box((0.26 if y > -1 else 0.44, 0.045, 0.035), (SKIRT - (0.17 if y > -1 else 0.26), y, 1.665), fine, "paint", 0.008, chart="olive")
    if fine == WHOLE:
        for y0, y1 in zip(ends, ends[1:]):
            for d in (0.10, 0.66):
                b.box((0.03, 0.10, 0.07), (SKIRT + 0.012, y0 + d, 1.62), fine, "steel", 0.01)
                b.round([(0.022, 0), (0, 0.018)], 8, (SKIRT + 0.02, y0 + d, 1.52), OUT, "steel")
            b.box((0.02, 0.018, 1.12), (SKIRT + 0.004, y1, 1.1), fine, "dark", 0.004)
    return b


# ---------------------------------------------------------------- turret

def turret(fine):
    b, whole = Part(), fine == WHOLE
    y = RING_Y
    b.round([(0.88, 1.78), (0.88, 1.88)], 24 if whole else 14 if fine else 8, (0, y, 0), chart="tside")
    # A six-sided house: a front plate, cheeks, long sides, and a tail that draws in.
    foot = [(-0.64, y - 1.06), (0.64, y - 1.06), (1.00, y - 0.34), (0.98, y + 0.42), (0.80, y + 0.92), (-0.80, y + 0.92), (-0.98, y + 0.42), (-1.00, y - 0.34)]
    head = [(-0.52, y - 0.94), (0.52, y - 0.94), (0.79, y - 0.28), (0.78, y + 0.38), (0.66, y + 0.76), (-0.66, y + 0.76), (-0.78, y + 0.38), (-0.79, y - 0.28)]
    b.loft(prism(foot, head, 1.85, ROOF), crease=20, wrap=True, ends=(False, True))
    # The stowage bin on its tail.
    b.loft(prism([(-0.72, y - 1.56), (0.72, y - 1.56), (0.80, y - 1.06), (-0.80, y - 1.06)][::1],
                 [(-0.70, y - 1.52), (0.70, y - 1.52), (0.78, y - 1.02), (-0.78, y - 1.02)], 1.90, 2.26), crease=20, wrap=True, ends=(True, True))
    # The commander's cupola with its five blocks of glass.
    at = (0, y - 0.62, 0)
    rim = [(0.41, 2.34), (0.40, 2.43), (0.35, 2.45), (0.34, 2.57), (0.385, 2.59), (0.375, 2.655), (0.30, 2.66)]
    b.round(rim if fine else [rim[k] for k in (0, 2, 3, 5)], 28 if whole else 14 if fine else 8, at, crease=40)
    for k in range(5):
        t = turned(2, 90 + 72 * k)
        b.box((0.10, 0.23, 0.10), np.add(at, t @ [0.33, 0, 2.50]), fine, "dark", 0.01, t, chart="black")
        if whole:
            b.box((0.05, 0.30, 0.03), np.add(at, t @ [0.37, 0, 2.565]), fine, turn=t)
            b.box((0.05, 0.30, 0.03), np.add(at, t @ [0.37, 0, 2.435]), fine, turn=t)
    if fine:
        # The gunner's and loader's vents on the roof.
        b.round([(0.15, 2.32), (0.15, 2.405), (0.10, 2.425), (0, 2.43)], 20 if whole else 9, (0.02, y + 0.30, 0), crease=40)
        side = Part()
        side.box((0.09, 0.10, 0.10), (0.62, y + 0.12, 2.39), fine, "steel")
        both(b, side)
    if whole:
        for x in (-0.5, 0.5):
            b.box((0.30, 0.26, 0.03), (x, y + 0.42, 2.37), fine)
        b.box((1.30, 0.015, 0.02), (0, y - 0.04, 2.38), fine, "dark", 0.003)
        for x in np.linspace(-0.6, 0.6, 7):
            b.box((0.10, 0.02, 0.05), (x, y - 1.55, 2.18), fine, "steel", 0.004)
        b.box((1.42, 0.03, 0.03), (0, y - 1.545, 2.20), fine, "dark", 0.004)
        d = Part()
        for y0 in (y - 0.27, y + 0.32):
            d.box((0.03, 0.02, 0.42), (0.90, y0, 2.09), fine, "dark", 0.003, turned(1, -20))
        d.box((0.05, 0.10, 0.10), (0.92, y + 0.02, 2.06), fine, "steel", 0.01, turned(1, -20))
        both(b, d)
    return b


def ring(half):
    """Where the turret's plates run, seen from above: along both sides and round the tail in one sweep. Half of it, from the front."""
    y = RING_Y
    line = [(1.03, y + 1.12), (1.30, y + 0.74), (1.36, y + 0.45), (1.37, y - 0.45)]
    for a in np.radians(np.linspace(0, 90, {WHOLE: 19, NEAR: 7}.get(half, 4))[1:]):
        line.append((1.37 * math.cos(a) ** 0.72, y - 0.45 - 1.36 * math.sin(a) ** 0.86))
    return np.array(line)


def collar(fine):
    """The plates round the turret, nearly closed: open ahead for the gun, with a double door on each side."""
    b = Part()
    half = ring(fine)
    line = np.concatenate([half, half[-2::-1] * [-1, 1]])[::-1]
    low, high = np.full(len(line), 1.80), np.full(len(line), 2.36)
    low[[0, -1]] = 1.86
    b.hollow([[(x, y, z0), (x, y, z1)] for (x, y), z0, z1 in zip(line, low, high)], 0.022, chart="", inside="collar in")
    if fine:
        # Slim arms, two to a side and two behind, below the plates' upper edge.
        side = Part()
        for a, c in (((0.80, RING_Y + 0.62, 2.22), (1.31, RING_Y + 0.66, 2.24)), ((0.84, RING_Y - 0.40, 2.26), (1.35, RING_Y - 0.44, 2.26)),
                     ((0.60, RING_Y - 1.42, 2.18), (0.80, RING_Y - 1.62, 2.20))):
            rod(side, a, c, 0.018, 6 if fine == WHOLE else 4, "steel", "gunmetal")
        both(b, side)
    if fine != WHOLE:
        return b
    d = Part()
    for y in (RING_Y + 0.42, RING_Y + 0.02, RING_Y - 0.38):
        d.box((0.02, 0.018, 0.55), (1.372, y, 2.08), fine, "dark", 0.004)
    for y in (RING_Y + 0.42, RING_Y - 0.38):
        for z in (1.91, 2.25):
            d.box((0.035, 0.11, 0.05), (1.385, y, z), fine, "steel", 0.01)
    d.box((0.04, 0.10, 0.03), (1.39, RING_Y + 0.08, 2.10), fine, "steel", 0.008)
    d.box((0.018, 0.018, 0.55), (1.17, RING_Y - 1.17, 2.08), fine, "dark", 0.004)
    both(b, d)
    for x in (-0.45, 0.45):
        b.box((0.018, 0.02, 0.55), (x, RING_Y - 1.77, 2.08), fine, "dark", 0.004)
    return b


# Along the barrel: (radius, y). The sleeve over the brake cylinders, then the tube, which draws in once.
TUBE = [(0.185, 1.28), (0.185, 1.42), (0.155, 1.46), (0.150, 1.86), (0.125, 1.90), (0.115, 2.40), (0.103, 2.44), (0.092, 3.76)]
BRAKE = [(0.092, 3.74), (0.152, 3.78), (0.155, 3.86), (0.098, 3.875), (0.098, 3.945), (0.155, 3.96), (0.152, 4.02), (0.088, 4.035), (0.092, 4.09), (0.075, MUZZLE)]


def gun(fine):
    b, whole = Part(), fine == WHOLE
    # The mantlet, rounded in height, in its frame.
    t = np.linspace(-70, 70, 9 if whole else 5 if fine else 3)
    rows = [[(x, 0.93 + 0.34 * math.cos(math.radians(a)), FIRE + 0.03 + 0.235 * math.sin(math.radians(a)) / math.sin(math.radians(70))) for a in t]
            for x in (-0.46, 0.46)]
    b.loft(rows, crease=50)
    for x, flip in ((0.46, 1), (-0.46, -1)):
        o = [(x, y, z) for _, y, z in rows[0]] + [(x, 0.93, FIRE + 0.265), (x, 0.93, FIRE - 0.205)]
        b.mesh(o, [(0, k, k + 1)[::flip] for k in range(1, len(o) - 1)])
    n = 24 if whole else 12 if fine else 7
    b.round(TUBE if fine else [TUBE[k] for k in (0, 3, 4, 7)], n, (0, 0, FIRE), AHEAD, crease=40)
    b.round(BRAKE if fine else [BRAKE[k] for k in (0, 1, 6, 9)], n, (0, 0, FIRE), AHEAD, "tube", 35)
    b.round([(0.075, MUZZLE), (0.05, MUZZLE - 0.02), (0, MUZZLE - 0.03)][::1 if fine else 2], n, (0, 0, FIRE), AHEAD, "dark", chart="black")
    if fine:
        rod(b, (-0.30, 1.22, FIRE + 0.02), (-0.30, 1.38, FIRE + 0.02), 0.03, 5, "tube", "gunmetal")
        for s in (-1, 1):  # the brake's two open windows a side
            for y in (3.91, 3.99 + 0.005):
                b.box((0.02, 0.055, 0.10), (s * 0.097, y, FIRE), fine, "dark", 0.004, chart="black")
    if whole:
        for x in (-0.38, 0.38):
            for z in (-0.12, 0.17):
                b.round([(0.025, 0), (0, 0.02)], 8, (x, 1.225, FIRE + z), AHEAD, "steel")
    return b


def hatch(fine):
    """The cupola's round lid, shut."""
    b = Part()
    lid = [(0.30, 2.655), (0.29, 2.68), (0, 2.685)]
    b.round(lid, 24 if fine == WHOLE else 12 if fine else 7, (0, RING_Y - 0.62, 0), crease=40, chart="ttop")
    if fine == WHOLE:
        b.box((0.20, 0.03, 0.03), (0, RING_Y - 0.62, 2.70), fine, "steel", 0.006)
        b.box((0.10, 0.14, 0.04), (0, RING_Y - 0.90, 2.675), fine, "steel", 0.006)
    return b


# ---------------------------------------------------------------- what rolls

def road_wheel(fine):
    b, r = Part(), WHEEL_R
    n = 40 if fine == WHOLE else 12 if fine else 8
    edge = [(r, -0.12), (r, 0.12)] if fine != WHOLE else [(r, -0.12), (r, 0.11), (0.97 * r, 0.12)]
    b.round(edge, n, turn=OUT, mat="rubber", chart="rubber" if fine != WHOLE else "wheel")
    disc = [(r if fine != WHOLE else 0.97 * r, 0.12), (0.77 * r, 0.118), (0.72 * r, 0.085), (0.36 * r, 0.10), (0.30 * r, 0.15), (0, 0.17)]
    if fine == WHOLE:
        b.round(disc[:2], n, turn=OUT, mat="rubber", chart="wheel")
        b.round(disc[1:], n, turn=OUT, mat="hub", crease=30, chart="wheel")
        for k in range(8):
            a = k * math.tau / 8
            b.round([(0.013, 0), (0, 0.016)], 6, (0.092, 0.55 * r * math.cos(a), 0.55 * r * math.sin(a)), OUT, "steel", chart="wheel")
        b.box((0.012, 0.03, 0.05), (0.165, 0.03, 0), fine, "steel", 0.004, chart="wheel")
        return b
    b.round([disc[0], disc[2], disc[5]] if fine else [disc[0], disc[5]], n, turn=OUT, crease=70, mat="hub", chart="wheel")
    return b


def idler(fine):
    b, r = Part(), IDLER_R
    n = 40 if fine == WHOLE else 14 if fine else 9
    b.round([(r, -0.17), (r, 0.17)], n, turn=OUT, mat="steel", chart="wheel2" if fine == WHOLE else "gunmetal")
    if fine != WHOLE:
        b.round([(r, 0.17), (0.3 * r, 0.15), (0, 0.21)] if fine else [(r, 0.17), (0, 0.19)], n, turn=OUT, crease=70, mat="hub", chart="wheel2")
        return b
    b.round([(r, 0.17), (0.80 * r, 0.17), (0.78 * r, 0.02)], n, turn=OUT, mat="hub", chart="wheel2")
    b.round([(0.8 * r, -0.05), (0, -0.05)], n, turn=OUT, mat="dark", chart="wheel2")
    for k in range(7):
        a = k * math.tau / 7
        rod(b, (0.12, 0, 0), (0.12, 0.82 * r * math.cos(a), 0.82 * r * math.sin(a)), 0.034, 10, "hub", "wheel2")
    b.round([(0.27 * r, 0), (0.27 * r, 0.19), (0.18 * r, 0.21), (0, 0.21)], 20, turn=OUT, mat="hub", chart="wheel2")
    return b


def sprocket(fine):
    b, r = Part(), SPROCKET_R
    n = 40 if fine == WHOLE else 14 if fine else 9
    teeth = 20
    b.round([(r - 0.04, -0.16), (r - 0.04, 0.10)], n, turn=OUT, mat="dark", chart="black")
    if fine:
        a = (np.arange(teeth * 2) + 0.5) * math.tau / teeth / 2
        far = np.where(np.arange(teeth * 2) % 2, r + 0.050, r - 0.02)
        rim = np.column_stack([np.full(len(a), 0.13), far * np.cos(a), far * np.sin(a)])
        b.mesh(np.concatenate([rim, [[0.13, 0, 0]]]), [(k, (k + 1) % len(a), len(a)) for k in range(len(a))], "hub", 60, "wheel3")
    else:
        b.round([(r + 0.02, 0.13), (0, 0.15)], n, turn=OUT, mat="hub", chart="wheel3")
    cap = [(0.36 * r, 0.13), (0.34 * r, 0.20), (0.16 * r, 0.23), (0, 0.23)]
    if fine:
        b.round(cap if fine == WHOLE else cap[::3] + [], n if fine == WHOLE else 8, turn=OUT, mat="hub", crease=40, chart="wheel3")
    if fine == WHOLE:
        for k in range(6):
            a = (k + 0.5) * math.tau / 6
            b.round([(0.062, 0), (0.058, 0.012), (0, 0.012)], 16, (0.125, 0.63 * r * math.cos(a), 0.63 * r * math.sin(a)), OUT, "dark", chart="wheel3")
        for k in range(12):
            a = k * math.tau / 12
            b.round([(0.014, 0), (0, 0.016)], 6, (0.13, 0.88 * r * math.cos(a), 0.88 * r * math.sin(a)), OUT, "steel", chart="wheel3")
    return b


def rollers(fine):
    b = Part()
    if fine:
        for y in ROLLERS:
            b.round([(ROLLER_R, -0.12), (ROLLER_R, 0.10), (0, 0.13)], 20 if fine == WHOLE else 8, (WHEEL_X, y, ROLLER_Z), OUT, "steel", chart="gunmetal")
    return b


def belt():
    line = T.wrap([(*IDLER, IDLER_R), (*SPROCKET, SPROCKET_R)] + [(y, WHEEL_Z, WHEEL_R) for y in WHEELS])
    return T.Belt(T.rested(line, [(y, ROLLER_Z + ROLLER_R) for y in ROLLERS]), 99, 3, TRACK, 0.040, M)


# ---------------------------------------------------------------- colour

LOOK = {"paint": np.array([206, 172, 108.]), "sun": np.array([226, 200, 146.]), "deep": np.array([72, 54, 32.]), "steel": np.array([96, 84, 72.]),
        "gun": np.array([150, 128, 88.]), "mud": np.array([124, 98, 68.]), "worn": np.array([176, 160, 140.]), "bleach": 0.55, "wear": 0.8, "mud high": 5.2}
GREEN = np.array([96, 102, 66.])


def colours(p):
    """Dark yellow with green in slanted bands, sprayed with soft edges, as on the painting."""
    c = np.broadcast_to(LOOK["paint"], p.shape).copy()
    q = p[..., 1] * 0.86 - p[..., 2] * 0.62 + np.abs(p[..., 0]) * 0.5
    wave = np.sin(q * math.tau / 6.4 + 2.8 * (noise3(p, 5.5, 31) - 0.5)) + 1.2 * (noise3(p, 3.0, 32) - 0.5)
    return mix(c, GREEN, np.clip((wave - 0.40) / 0.30, 0, 1) * 0.95)


# ---------------------------------------------------------------- the whole

TONES = {"inner": ("paint", (72, 72), (122, 100, 66), 0.62), "collar in": ("paint", (72, 40), (176, 146, 94), 0.8),
         "olive": ("paint", (40, 40), (176, 146, 92), 0.95), "gunmetal": ("steel", (40, 40), (112, 98, 78), 0.9),
         "rust": ("steel", (48, 40), (112, 72, 48), 0.95), "black": ("dark", (20, 20), (30, 26, 22), 1), "lens": ("lamp", (16, 16), (214, 208, 186), 1),
         "rubber": ("rubber", (40, 24), (54, 50, 46), 0.9)}


def charts():
    y, z, x = [0, 1, 0], np.array([0, 0, 1]), [1, 0, 0]
    return {
        "hull": T.flats("", (-1.47, -2.98, 0.36), (1.47, 2.98, 1.90), (13, 12.5, 14, 11)),
        "skirt": [Flat("skirt", y, -z, x, (-2.50 * M, -1.72 * M), (2.16 * M, -0.52 * M), 18.5, both=True)],
        "turret": T.flats("t", (-1.04, -1.48, 1.76), (1.04, 1.08, 2.72), (11, 14, 9, 9)),
        "collar": T.flats("c", (-1.40, -1.72, 1.78), (1.40, 1.26, 2.38), (17, 6, 7, 15)),
        "gun": T.flats("g", (-0.48, 0.9, 1.70), (0.48, 4.12, 2.24), (10, 10, 13, 2)), "rollers": [],
        "wheel": T.disc("wheel", WHEEL_R, 24), "idler": T.disc("wheel2", IDLER_R, 20), "sprocket": T.disc("wheel3", SPROCKET_R + 0.05, 18),
        "plain": T.patches(TONES),
        "belt": T.tread(LOOK, ((0.5, 0.07, 0.8), (0.24, 0.04, 0.35), (0.76, 0.04, 0.35)),
                        lambda v: np.maximum(np.clip(1.6 - np.abs(v - 0.32) * 34, 0, 1), np.clip(1.6 - np.abs(v - 0.68) * 34, 0, 1))),
    }


# Each part's builder, its bone, and whether it is made for the left side alone and mirrored.
PARTS = {"hull": (hull, HULL, False), "skirt": (skirts, HULL, True), "rollers": (rollers, HULL, True), "turret": (turret, TURRET, False),
         "collar": (collar, TURRET, False), "gun": (gun, GUN, False), "hatch": (hatch, HATCH, False)}
SHARES = {"hatch": "turret"}  # parts painted on another's pictures
SHADED = {k: ("turret", "hatch", "gun", "collar") for k in ("turret", "collar")}
ROLLING = {"wheel": road_wheel, "idler": idler, "sprocket": sprocket}
PLACES = [("wheel", y, WHEEL_Z, WHEEL_R) for y in WHEELS] + [("idler", *IDLER, IDLER_R), ("sprocket", *SPROCKET, SPROCKET_R)]
BAR = ((0.12, 0.040), (0.88, 0.040))  # where along a link its edge rises, and how high


def rig():
    middle = np.array([0, 0, 0.6]) * M
    ring_at, seat, hinge = np.array([0, RING_Y, 1.82]) * M, np.array(TRUNNION) * M, np.array([0, RING_Y - 0.94, 2.66]) * M

    def shot(t, back_, spring):
        # The hull is thrown back on its springs and squats at the tail; the gun slides home more slowly.
        body = T.tilt(2.6 * spring, 0, middle, (0, -0.55 * max(spring, 0), 0))
        return body, T.STILL, T.tilt(0, 0, seat, (0, -0.47 * M * back_, 0)), T.STILL

    def loss(t):
        # Its ammunition goes up: the hatch flies open, the turret jumps in its ring and settles askew, the hull drops on one side.
        up = math.sin(min(t / 0.45, 1) * math.pi)
        fall = T.ease((t - 0.1) / 0.6)
        body = T.tilt(-0.9 * fall + 1.5 * up, -2.4 * fall, middle, (0, 0, 0.5 * up))
        crown = np.array(T.tilt(3.5 * up + 5.0 * fall, 7.0 * fall, ring_at, (0.5 * fall, -0.5 * fall, 2.6 * up + 0.75 * fall)))
        spin = np.column_stack([turned(2, 9 * fall), ring_at + [0, 0, T.STONE] - turned(2, 9 * fall) @ (ring_at + [0, 0, T.STONE])])
        return body, T.then(crown, spin), T.tilt(-9.0 * T.ease((t - 0.2) / 0.5), 0, seat), T.tilt(112 * T.ease(t / 0.3), 0, hinge)
    return {"sprung": True, "drive": 0.55, "middle": middle, "shot": shot, "loss": loss}


def sizes(own, line):
    """What `panzer-parts.json` lists, read off the shapes in metres."""
    def reach(names, axis):
        p = np.concatenate([own[n].get("p") for n in names]).reshape(-1, 3) / M
        return p[:, axis].min(), p[:, axis].max()
    tail, nose = reach(["hull"], 1)
    lower = [p for p in line.line / M if p[1] < WHEEL_Z - WHEEL_R + 0.012]
    contact = max(p[0] for p in lower) - min(p[0] for p in lower)
    return {
        "hull length": nose - tail, "superstructure roof": BOX_TOP + DECK, "turret roof": max(ROOF), "drive wheel over its teeth": 2 * (SPROCKET_R + 0.05), "idler with its belt": 2 * (IDLER_R + 0.04),
        "length with gun": reach(["gun"], 1)[1] - tail, "width over plates": 2 * reach(["skirt"], 0)[1],
        "width over guards": 2 * TRACK[1] + 0.02, "height": reach(["hatch"], 2)[1], "fire height": FIRE, "ground clearance": reach(["hull"], 2)[0],
        "track width": TRACK[1] - TRACK[0], "link pitch": line.long / M / line.links, "track contact": contact, "middle to middle of tracks": sum(TRACK),
        "road wheel": 2 * WHEEL_R, "between road wheels": WHEELS[0] - WHEELS[1],
    }


if __name__ == "__main__":
    T.command(__doc__, sys.modules[__name__])
