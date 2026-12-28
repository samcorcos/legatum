#!/usr/bin/env python3
"""Build the 3D map's Rocket Artillery: `assets/tabletop/unit-rockets/`.

    python3 tools/art/tabletop/units/wheels.py             write the pack
    python3 tools/art/tabletop/units/wheels.py --check     rebuild it in memory and compare it with the pack
    python3 tools/art/tabletop/units/wheels.py --out DIR   write it somewhere else

Needs NumPy and Pillow. Every shape and colour is a number in this file or in `bake.py`, which says how the paint is made. The stone
is the Tank's. The motion is the old pack's, read from Git, with its wheels moved to where these ones are.
"""
import argparse
import json
import math
from pathlib import Path

import numpy as np

import bake
from bake import AHEAD, FAR, FINE, MATS, NEAR, OUT, ROOT, WHOLE, Body, Flat, Patch, Tread, mix, noise3, turned

SOURCE = "37189485a2d9cd6f55ad677c672ef6ca5e960454"
PACK = ROOT / "assets/tabletop/unit-rockets"
SIZE, QUALITY = (1024, 512), 90

R, HALF, TRACK = 3.5, 1.45, 6.2  # a wheel's radius, half its width, how far out its middle is
AXLES = (-13.1, -5.8, 10.3)
OLD_AXLES, OLD_Z = (-12.573, -5.313, 9.206), 6.039
HUB = [(0.55 * R, 1.25), (0.47 * R, 0.75), (0.3 * R, 0.8), (0.27 * R, 1.35), (0.13 * R, 1.5), (0.11 * R, 1.75), (0, 1.8)]
TILT, MIDDLE = 33, np.array([0, -7.2, 16.1])  # the tubes' rise and the middle of their case
LEAN = turned(0, TILT)
ACROSS, UP, BORE, FRONT = 1.27, 1.27, 0.6, 6.9


def arch(y, wide, high, foot, fine, square=3.4):
    """An outline across the vehicle: up one side, over a rounded top, down the other."""
    t = np.linspace(0, math.pi, 25 if fine == WHOLE else 9 if fine else 7)
    c, s = np.cos(t), np.sin(t)
    drop = min(high - foot, 1.7)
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


def both(b, side):
    b.take(side)
    b.take(side, mirror=True)


def cab(b, fine):
    whole = fine == WHOLE
    b.loft([plan(z, w, y0, y1, r, fine) for z, w, y0, y1, r in (
        (4.6, 5.45, 2.4, 8.5, 0.5), (5.1, 5.6, 2.3, 8.6, 0.6), (9.7, 5.7, 2.3, 8.7, 0.7), (10.35, 5.5, 2.45, 8.55, 0.7))],
        crease=50, wrap=True, ends=(False, True))
    # The glass stands inside its posts, under a rounded roof.
    foot, head = (10.3, 5.05, 2.75, 8.2), (13.9, 4.6, 2.75, 7.25)
    b.loft([plan(z, w, y0, y1, 0.25, FAR) for z, w, y0, y1 in (foot, head)], "glass", 30, True)
    roof = [(13.55, 5.0, 2.3, 7.75, 0.8), (13.95, 5.15, 2.2, 7.95, 0.9), (14.5, 4.95, 2.4, 7.7, 1.0), (14.95, 4.2, 3.0, 6.9, 1.2)]
    b.loft([plan(z, w, y0, y1, r, fine) for z, w, y0, y1, r in (roof if fine else roof[1:])], crease=60, wrap=True, ends=(False, True))
    lean = -math.degrees(math.atan2(0.95, 3.6))
    side = Body()
    side.box((0.62, 0.62, 3.7), (4.85, 7.75, 12.1), fine, turn=turned(0, -lean) @ turned(1, -7))
    side.box((0.62, 0.75, 3.7), (4.85, 2.85, 12.1), fine, turn=turned(1, -7))
    if fine:
        side.box((0.4, 0.4, 3.6), (4.93, 5.9, 12.1), fine, turn=turned(1, -7))
        # The mirror on its arm.
        side.box((1.5, 0.16, 0.16), (6.0, 8.3, 11.0), fine, "steel", 0.05, turned(1, -20))
        side.box((0.75, 0.3, 1.5), (6.7, 8.4, 11.9), fine, "paint", 0.1)
    both(b, side)
    b.box((0.4, 0.5, 3.7), (0, 7.78, 12.1), fine, turn=turned(0, -lean))
    b.box((9.0, 0.4, 0.9), (0, 2.5, 11.0), fine)
    if not whole:
        return
    d = Body()
    d.box((0.12, 0.13, 5.1), (5.72, 3.0, 7.5), fine, "dark", 0.03)
    d.box((0.12, 0.13, 5.1), (5.72, 7.75, 7.5), fine, "dark", 0.03)
    d.box((0.12, 4.75, 0.13), (5.7, 5.4, 5.1), fine, "dark", 0.03)
    d.box((0.3, 1.1, 0.28), (5.85, 3.9, 9.0), fine, "steel", 0.08)
    d.box((0.16, 3.6, 0.16), (5.75, 5.4, 6.8), fine, bevel=0.05)
    for z in (6.2, 9.2):
        d.box((0.3, 0.3, 0.6), (5.8, 7.95, z), fine, bevel=0.08)
    # Wipers, seen on the glass.
    d.box((0.1, 0.12, 2.5), (2.6, 8.2, 11.6), fine, "dark", 0.03, turned(0, -lean) @ turned(1, 38))
    both(b, d)
    for x in (-2.4, 0, 2.4):
        b.box((0.16, 4.4, 0.14), (x, 5.0, 14.98), fine, bevel=0.05)


def bonnet(b, fine):
    rows = [(8.3, 4.5, 10.2), (11.5, 4.25, 9.95), (14.4, 3.95, 9.5), (15.35, 3.85, 9.1), (15.75, 3.65, 8.5)]
    b.loft([arch(y, w, z, 5.2, fine) for y, w, z in (rows if fine else [rows[0], rows[2], rows[4]])][::-1], crease=50)
    y = 15.72
    nose = arch(y, 3.65, 8.5, 5.0, fine)
    b.mesh(nose, [(0, k, k + 1) for k in range(1, len(nose) - 1)], "dark" if fine else "paint", 30)
    # The grille: a frame with upright bars before the dark.
    if fine:
        for x in np.linspace(-2.75, 2.75, 8):
            b.box((0.36, 0.42, 3.0), (x, y + 0.2, 6.75), fine, bevel=0.12)
        b.box((7.0, 0.5, 0.45), (0, y + 0.22, 8.35), fine)
        b.box((7.2, 0.5, 0.5), (0, y + 0.22, 5.15), fine)
        for s in (-1, 1):
            b.box((0.45, 0.5, 3.6), (s * 3.35, y + 0.22, 6.75), fine)
    if fine == WHOLE:
        for s in (-1, 1):
            for k in range(9):
                b.box((0.22, 0.24, 0.95), (s * 4.3, 9.6 + k * 0.42, 8.3), fine, "dark", 0.05)
            b.box((0.16, 4.1, 0.14), (s * 4.35, 11.3, 8.95), fine, bevel=0.04)
            b.box((0.16, 4.1, 0.14), (s * 4.35, 11.3, 7.65), fine, bevel=0.04)
            b.box((0.5, 0.3, 0.4), (s * 3.7, 13.6, 9.0), fine, "steel", 0.08)
        for x in (-2.3, 2.3):
            b.box((0.16, 6.0, 0.12), (x, 11.7, 9.95), fine, bevel=0.04, turn=turned(0, -4))
        b.box((0.9, 6.4, 0.16), (0, 11.7, 10.08), fine, bevel=0.06, turn=turned(0, -4))


def guard(outline, x0, x1, fine, lip=0.7):
    """A pressed mudguard along an outline in (y, z), its outer edge turned down."""
    b = Body()
    o = np.asarray(outline, float)
    way = np.gradient(o, axis=0)
    way = np.stack([way[:, 1], -way[:, 0]], -1) / np.linalg.norm(way, axis=1)[:, None]
    way *= np.sign(way[:, 1:].sum()) or 1
    steps = [(x0, 0.1), (x1 - 0.55, 0), (x1 - 0.12, -0.14), (x1, -0.42), (x1, -lip)] if fine == WHOLE else [
        (x0, 0.08), (x1 - 0.4, 0), (x1, -0.3), (x1, -lip)] if fine else [(x0, 0), (x1, -0.05), (x1, -lip)]
    rows = np.array([[[x, *(p + w * d)] for x, d in steps] for p, w in zip(o, way)])
    b.loft(rows if o[0, 0] < o[-1, 0] else rows[::-1], crease=50)
    # The pictures from ahead and behind show what stands before it, so only the nose of the front one uses them.
    n = b.get("n").mean(1)
    chart = np.where(np.abs(n[:, 0]) > 0.7, "side", "top")
    b.rows["chart"] = [np.where((n[:, 1] > 0.75) & (b.get("p")[..., 1].mean(1) > 14), "front", chart)]
    return b


def lamp(b, at, r, fine):
    n = 20 if fine == WHOLE else 9 if fine else 6
    shell = [(0.55 * r, -1.0), (0.95 * r, -0.3), (1.05 * r, 0.25), (0.88 * r, 0.32)]
    b.round(shell if fine else shell[1:3], n, at, AHEAD)
    b.round([(0.88 * r, 0.22), (0.5 * r, 0.42), (0, 0.5)] if fine == WHOLE else [(1.0 * r, 0.25), (0, 0.45)], n, at, AHEAD, "lamp", chart="front")


def chassis(b, fine):
    whole = fine == WHOLE
    for s in (-1, 1):
        b.box((0.9, 32.0, 1.6), (s * 2.3, -0.8, 5.0), fine, "dark")
    for y in AXLES:
        b.box((11.0, 0.9, 0.9), (0, y, R), fine, "dark")
        if fine:
            b.round([(0, -1.2), (1.3, -0.6), (1.3, 0.6), (0, 1.2)], 8, (0, y, R), AHEAD, "dark")
    side = Body()
    f = [(5.6, 4.6), (6.3, 6.1), (7.3, 7.5), (8.6, 8.1), (12.0, 8.1), (14.6, 7.95), (15.5, 7.5), (15.95, 6.6), (16.05, 5.2)]
    side.take(guard(f if fine else [f[k] for k in (0, 2, 3, 5, 7, 8)], 3.7, 7.75, fine))
    r = [(-17.3, 5.9), (-16.6, 7.35), (-15.9, 7.7), (-2.9, 7.7), (-2.2, 7.35), (-1.3, 5.9)]
    side.take(guard(r if fine else [r[k] for k in (0, 2, 3, 5)], 3.2, 7.75, fine, 0.95))
    lamp(side, (5.55, 16.05, 6.7), 1.05, fine)
    if fine:
        lamp(side, (6.95, 15.75, 7.75), 0.42, fine)
        side.box((0.6, 0.35, 0.8), (6.6, -17.35, 6.1), fine, "red", 0.1, chart="rear")
    # The step below the door.
    side.box((2.2, 3.4, 0.3), (6.0, 4.1, 4.1), fine)
    if fine:
        side.box((1.4, 0.3, 1.5), (5.8, 5.5, 4.9), fine)
    # A jack at the tail, with its foot.
    side.box((1.0, 0.95, 5.0), (4.7, -17.25, 4.6), fine)
    side.box((0.5, 0.5, 1.6), (4.7, -17.25, 1.5), fine, "steel")
    side.box((1.9, 1.5, 0.35), (4.7, -17.25, 0.7), fine)
    if whole:
        side.box((1.3, 0.3, 0.5), (4.7, -17.7, 6.4), fine, "steel", 0.08)
        side.box((1.3, 0.3, 0.35), (4.7, -17.7, 3.0), fine, "steel", 0.08)
        for y in np.arange(-15.4, -3, 1.55):
            side.box((0.14, 0.26, 0.26), (7.76, y, 7.15), fine, "steel", 0.06)
        for y in (-15.7, -9.4, -3.1):
            side.box((0.16, 0.3, 0.9), (7.76, y, 7.2), fine, bevel=0.05)
    both(b, side)
    # The bumper with its hooks.
    b.box((15.2, 0.85, 1.6), (0, 16.75, 4.3), fine, bevel=0.2)
    if fine:
        for s in (-1, 1):
            b.solid(bake.tank.ring(0.62, 0.2, 9 if whole else 5), "steel", (s * 3.3, 17.35, 4.2), turned(2, 90), "iron")
    if whole:
        for x in (-6.6, -4.6, -1.5, 1.5, 4.6, 6.6):
            b.box((0.4, 0.2, 0.4), (x, 17.2, 4.6), fine, "steel", 0.08)
    # The deck.
    b.box((9.6, 18.0, 0.9), (0, -7.6, 7.75), fine)
    b.box((9.2, 0.6, 2.4), (0, -17.0, 6.2), fine)
    if whole:
        for y in np.arange(-15.5, 1.4, 2.4):
            b.box((9.3, 0.18, 0.16), (0, y, 8.22), fine, bevel=0.05)
        for x in (-3.2, 3.2):
            b.box((0.18, 17.6, 0.16), (x, -7.6, 8.22), fine, bevel=0.05)
    # The fuel tank on the left, with two straps, the battery box on the right, the stowage behind the cab.
    n = 12 if whole else 3 if fine else 2
    drum = plan(0, 1.75, -1.65, 1.65, 0.75, NEAR if fine == NEAR else fine)[:, [1, 0]]
    y0, y1 = -2.0, 2.15
    rows = [np.column_stack([6.0 + drum[:, 0], np.full(len(drum), y), 4.75 + drum[:, 1] * 0.95]) for y in (y0, y1)]
    b.loft(rows, crease=50, wrap=True, ends=(True, True))
    for y in (-1.0, 1.15) if fine else ():
        big = [np.column_stack([6.0 + drum[:, 0] * 1.06, np.full(len(drum), y + d), 4.75 + drum[:, 1] * 1.01]) for d in (-0.2, 0.2)]
        b.loft(big, "steel", 50, True)
    if whole:
        b.round([(0.55, 0), (0.55, 0.3), (0, 0.35)], 12, (6.3, 0.1, 6.3), mat="steel")
    b.box((3.2, 3.7, 2.7), (-6.0, 0.1, 5.0), fine)
    if whole:
        b.box((0.14, 3.0, 0.14), (-7.63, 0.1, 5.8), fine, "dark", 0.04)
        for y in (-0.9, 1.1):
            b.box((0.24, 0.4, 0.6), (-7.65, y, 5.6), fine, "steel", 0.06)
    b.box((4.2, 1.5, 3.6), (2.6, 1.35, 10.0), fine, bevel=0.2)
    b.box((3.4, 1.4, 2.4), (-2.9, 1.35, 9.4), fine, bevel=0.2)
    if whole:
        for x in (1.4, 3.8):
            b.box((0.3, 1.7, 3.7), (x, 1.35, 10.0), fine, "steel", 0.06)
        b.box((0.3, 1.6, 2.5), (-2.9, 1.35, 9.4), fine, "steel", 0.06)
    cab(b, fine)
    bonnet(b, fine)


def mount(b, fine):
    """The turntable, and the two arms and rams that hold the case."""
    whole = fine == WHOLE
    b.round([(3.9, 8.1), (3.9, 8.6), (3.4, 8.75), (3.4, 9.5), (3.0, 9.7), (0, 9.7)] if fine else [(3.8, 8.1), (3.4, 9.5), (0, 9.6)],
            30 if whole else 12 if fine else 8, (0, -8.6, 0), chart="olive")
    b.box((5.6, 5.0, 1.0), (0, -8.8, 10.0), fine, chart="olive")
    side = Body()
    arm = [(-11.9, 9.4), (-7.2, 9.4), (-6.6, 10.4), (-9.3, 12.3), (-10.2, 13.5), (-11.3, 13.6), (-12.0, 12.5)]
    side.slab(arm, 3.0, 3.8, chart="olive")
    side.round([(0.95, -0.35), (0.95, 0.55), (0.5, 0.75), (0, 0.75)] if fine else [(0.95, 0.5), (0, 0.5)], 16 if whole else 8 if fine else 5,
               (3.7, -10.9, 12.4), OUT, "steel", chart="iron")
    # The ram, from the turntable's nose to the case.
    a, c = np.array([-6.2, 9.9]), np.array([-4.2, 14.0])
    way = math.degrees(math.atan2(*(c - a)))
    mid = (a + c) / 2
    side.box((1.0, 1.0, 3.2), (2.6, *(a * 0.68 + c * 0.32)), fine, turn=turned(0, -way), chart="olive")
    side.box((0.55, 0.55, 4.8), (2.6, *mid), fine, "steel", turn=turned(0, -way), chart="iron")
    if fine:
        side.round([(0.7, -0.6), (0.7, 0.6), (0, 0.65)], 7, (2.6, *a), OUT, "steel", chart="iron")
    both(b, side)


def case(fine):
    """The case and its forty tubes, lying level round 0: x across, y toward the muzzles, z up."""
    whole = fine == WHOLE
    b = Body()
    wide, high, tail, lip = 5 * ACROSS + 0.45, 2 * UP + 0.35, -7.0, 5.1
    o = [(x, z) for x, z in ((wide, -high), (wide, high - 0.35), (wide - 0.35, high), (-wide + 0.35, high), (-wide, high - 0.35), (-wide, -high))][::-1]
    b.loft([[[x, y, z] for x, z in o] for y in (tail, lip)], crease=20, wrap=True, ends=(True, False))
    b.box((2 * wide - 0.1, 0.1, 2 * high - 0.1), (0, lip - 0.75, 0), fine, "dark", chart="black")
    # Straps round it, and the rails below.
    for y, w in ((lip - 0.25, 0.55), (0.6, 0.45), (-3.2, 0.45), (tail + 0.35, 0.6)):
        if not fine and w < 0.5:
            continue
        k = 0.22
        ring = [(x + np.sign(x) * k, z + np.sign(z) * k) for x, z in o]
        b.loft([[[x, y + d, z] for x, z in ring] for d in (-w / 2, w / 2)], crease=20, wrap=True)
        if fine:
            for d in (-1, 1):
                rim = [[[x, y + d * w / 2, z] for x, z in q] for q in (o, ring)]
                b.loft(rim if d < 0 else rim[::-1], crease=20, wrap=True)
    for s in (-1, 1):
        b.box((0.8, 11.0, 0.9), (s * 2.6, -0.8, -high - 0.4), fine)
        if whole:
            b.box((0.16, 10.6, 0.2), (s * (wide + 0.05), -0.9, 0.9), fine, bevel=0.05)
            b.box((0.16, 10.6, 0.2), (s * (wide + 0.05), -0.9, -0.9), fine, bevel=0.05)
            for y in (-5.2, -1.3, 2.7):
                for z in (-2.2, 2.0):
                    b.box((0.2, 0.3, 0.3), (s * (wide + 0.05), y, z), fine, "steel", 0.08)
            b.box((0.4, 2.2, 0.35), (s * (wide + 0.2), -1.3, 0), fine, "steel", 0.1)
    if whole:
        for x in (-4.6, -1.55, 1.55, 4.6):
            b.box((0.18, 11.2, 0.14), (x, -0.9, high + 0.02), fine, bevel=0.05)
        for x in (-3.1, 3.1):
            b.box((1.6, 0.3, 0.4), (x, -5.0, high + 0.15), fine, "steel", 0.1)
    n = 14 if whole else 7 if fine else 6
    for i in range(10):
        for j in range(4):
            at = np.array([(i - 4.5) * ACROSS, 0, (j - 1.5) * UP])
            # The far copy keeps only the walls that show.
            if fine or i in (0, 9) or j in (0, 3):
                b.round([(BORE, lip - 0.8), (BORE, FRONT)], n, at, AHEAD, "tube", chart="tube" if whole else "pipe", start=0.3)
            if whole:
                b.round([(BORE, FRONT), (BORE - 0.13, FRONT + 0.03), (BORE - 0.17, FRONT - 1.4), (0, FRONT - 1.4)], n, at, AHEAD, "tube", chart="tube")
                b.round([(BORE, -0.12), (BORE * 0.8, -0.2), (0.18, -0.12), (0, 0.15)], n, at + [0, tail, 0], AHEAD @ np.diag([1, -1, -1]), "steel")
            else:
                b.round([(BORE, FRONT), (0, FRONT - (0.9 if fine else 0.5))], n, at, AHEAD, "tube", 89, "bore", start=0.3)
    return b


class Bore:
    """The mouth of a tube, the same picture for all forty."""
    auto, name, size = False, "bore", (26, 26)

    def place(self, p):
        q = p[..., [0, 2]]
        q = q - np.stack([(np.round(q[..., 0].mean(1) / ACROSS - 0.5) + 0.5) * ACROSS, (np.round(q[..., 1].mean(1) / UP - 0.5) + 0.5) * UP], -1)[:, None]
        return 13 + q / BORE * 12

    def paint(self, base):
        Y, X = np.mgrid[:26 * FINE, :26 * FINE] / FINE + 0.25 - 13
        r = np.hypot(X, Y) / 12
        c = np.tile(np.array([27, 23, 17.]), (*r.shape, 1))
        # The low side of the bore catches light a little way in.
        c = mix(c, [92, 78, 48], np.clip((r - 0.45) * 2.5, 0, 1) * np.clip(0.35 - Y / 12, 0, 1))
        return mix(c, base, np.clip((r - 0.76) * 14, 0, 1)), np.ones(r.shape, bool)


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
    c[is_["rubber"]] = [54, 53, 52]
    c = np.where(is_["rubber"][..., None], mix(c, MUD, 0.32 * noise3(p, 1.1, 4)), c)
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


# ---------------------------------------------------------------- the whole

def charts():
    x, y, z = np.eye(3)
    truck = [Flat("side", y, -z, x, (-18.2, -15.4), (17.7, 0), 11.5, both=True), Flat("top", y, x, z, (-18, -8), (17.7, 8), 10),
             Flat("front", -x, -z, y, (-8, -15.4), (8, 0), 10.5), Flat("rear", x, -z, -y, (-8, -15.4), (8, 0), 7)]
    tubes = [Flat("case side", y, -z, x, (-7.5, -4), (7.1, 4), 11, both=True), Flat("case top", y, x, z, (-7.5, -7.3), (7.1, 7.3), 10),
             Flat("case foot", y, x, -z, (-7.5, -7.3), (7.1, 7.3), 4), Flat("case rear", x, -z, -y, (-7.3, -4), (7.3, 4), 9),
             Flat("case front", -x, -z, y, (-7.3, -4), (7.3, 4), 5)]
    wheel = [Flat("disc", y, -z, x, (-R - 0.1, -R - 0.1), (R + 0.1, R + 0.1), 15, both=True), Tread("tread", 8, HALF, (72, 38))]
    plain = [Patch("olive", "paint", (90, 90)), Patch("pipe", "tube", (60, 40)), Patch("iron", "steel", (40, 40)), Patch("black", "dark", (20, 20))]
    return truck, tubes, wheel, plain, [Bore()]


def vehicle(fine, sets):
    truck, tubes, wheel, plain, bore = sets
    b, frame, load, one = Body(), Body(), case(fine), bake.tyre(fine, R, HALF, HUB)
    chassis(frame, fine)
    mount(frame, fine)
    if fine != WHOLE:
        frame.lay(truck + plain)
        load.lay(tubes + plain + bore)
        one.lay(wheel)
    b.take(frame)
    b.take(load, MIDDLE, LEAN)
    for k, y in enumerate(AXLES):
        for s in (0, 1):
            w = Body()
            w.take(one, (TRACK, y, R), bone=2 + k, ring=1 + 2 * k + s)
            b.take(w, mirror=bool(s))
    return b, frame, load, one


def build():
    sets = charts()
    truck, tubes, wheel, plain, bore = sets
    every = sum(sets, [])
    print(f"sheet {bake.stack(every, SIZE, 256):.0%} full")
    whole, frame, load, one = vehicle(WHOLE, sets)
    solid = whole.get("p")

    def truck_paint(mat, p, n, proud, free, uv):
        return finish(mat, p, n, proud, free, p[..., 2])

    def case_paint(mat, p, n, proud, free, uv):
        return finish(mat, p, n @ LEAN.T, proud, free, np.full(mat.shape, 9.0))

    def wheel_paint(mat, p, n, proud, free, uv):
        return finish(mat, p, n * [1, 0, 0], proud, free, np.full(mat.shape, 4.6))

    here, flat = (np.eye(3), np.zeros(3)), np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]], float)
    up = one.get("p") @ flat.T
    jobs = {}
    for c in truck:
        jobs[c.name] = (frame, truck_paint, solid, here)
    for c in tubes:
        jobs[c.name] = (load, case_paint, solid, (LEAN, MIDDLE))
    for c in wheel:
        # A wheel is shaded lying on its side, so that its shade is the same all the way round.
        jobs[c.name] = (one, wheel_paint, up, (flat, np.zeros(3)))
    for c in plain:
        jobs[c.name] = (None, case_paint, solid, here)
    stone = np.asarray(bake.Image.open(bake.tank.KEPT / "stone.png").convert("RGB"), float)
    jobs["bore"] = lambda: bore[0].paint(SUN * 0.95)
    picture = bake.sheet(every, SIZE, stone, jobs)
    old = json.loads(bake.git(SOURCE, "assets/tabletop/unit-rockets/manifest.json"))
    poses = np.frombuffer(bake.git(SOURCE, "assets/tabletop/unit-rockets/poses.f32"), "<f4").reshape(-1, old["bones"], 3, 4)
    poses = bake.rolled(poses, 1, {2 + k: (None, np.array([0, y, R + bake.STONE])) for k, y in enumerate(AXLES)})
    old["clips"]["march"]["stride"] = round(math.tau * R, 3)
    copies = [bake.level(k, vehicle(fine, sets)[0], every, SIZE, fine == NEAR) for k, fine in enumerate((NEAR, FAR))]
    return bake.pack("rockets", copies, picture, poses, old, SIZE, QUALITY)


def main():
    ask = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ask.add_argument("--check", action="store_true")
    ask.add_argument("--out", type=Path, default=PACK)
    ask = ask.parse_args()
    bake.write(build(), ask.out, ask.check)


if __name__ == "__main__":
    main()
