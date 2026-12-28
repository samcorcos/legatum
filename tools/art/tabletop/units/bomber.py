#!/usr/bin/env python3
"""Build the 3D map's Bomber: `assets/tabletop/unit-bomber/`.

    python3 tools/art/tabletop/units/bomber.py               write the pack
    python3 tools/art/tabletop/units/bomber.py --out DIR     write it somewhere else

Modelled on one real type, the North American B-25C/D: glazed nose, upper turret aft of the wing, clear tail cone. Its measured parts
are in `bomber.json`, and every build is checked against them. The hull is written in metres: `d` back from the nose, `h` up from
the belly. No drawing or painting is read. Needs NumPy, Pillow and Git: the stone and the stand come from the pack at SOURCE.

Bones: the base, the aircraft, its turret, two bay doors, four bombs. `flight.rs` adds the propellers and the lean in the wind.
"""
import argparse
import hashlib
import json
import subprocess
from io import BytesIO
from pathlib import Path

import numpy as np
from PIL import Image

from propellers import (CORNER, DARK, METAL, METAL_PALE, PI, ROOT, YELLOW, Craft, Sheet, around, blade_paint, canopy_paint, curve,
                        disc_spot, fold, fuselage_paint, glazing, mix, near_to, openness, over, plain, rivets, seam, step,
                        strip_spot, tone, tube, worn)

SOURCE = "7450f6e19f3f2c27316f774be2e4493509fe028f"
SIZE, STONE_AT = 1024, 768  # The stone's own 256 by 256 picture sits in the sheet's upper right corner.
K, NOSE, BELLY = 1.8, 15.4, 20.6  # Map units to a metre, and where the nose and the belly lie.
OLIVE, OLIVE_PALE = np.array([107, 108, 74.0]), np.array([168, 164, 126.0])
GREY, GREY_PALE = np.array([176, 176, 170.0]), np.array([214, 213, 206.0])
PRIMER = np.array([92, 104, 62.0])
TURRET, DOORS, BOMBS = 2, (3, 4), (5, 6, 7, 8)
BONES = 9
BAY, SILL = (5.4, 8.3), 0.854  # How far back the bay begins and ends, and where round the hull its doors hinge.
STRIKE, FALL, WAIT, HIT = 36, 30, 24, 0.35
AHEAD = np.array([0, 1.0, 0])


def Y(d):
    return NOSE - K * np.asarray(d, float)


def Z(h):
    return BELLY + K * np.asarray(h, float)


def loft(rows, power):
    """A body from rows of how far back, half its width, its top and its bottom, in metres."""
    return tube([(Y(d), K * w, Z((top + low) / 2), K * (top - low) / 2, K * (top - low) / 2) for d, w, top, low in rows], power)


def panels(base, pale, seed, across, along, extra):
    """The skin of a wing: fine joints and rivets, each panel a shade of its own, and rubbed edges."""
    def color(a, y, c, edge):
        rgb = tone(base, a, y, seed, 0.1)
        i = np.searchsorted(across, a)
        j = np.searchsorted(along, c) if along else 0 * i
        rgb = rgb * (1 + 0.045 * np.sin(12.9 * i + 7.7 * j + seed))[..., None]
        d = near_to(a, across)
        rgb = rivets(seam(rgb, d, 0.05, 0.26, 0.09), y, np.abs(d) - 0.2, 0.45, 0.16)
        for share in along:
            e = (c - share) * 5
            rgb = rivets(seam(rgb, e, 0.05, 0.26, 0.09), a, np.abs(e) - 0.2, 0.45, 0.16)
        return extra(worn(rgb, edge, pale, seed + 5, a, y, 0.3, 0.75), a, y, c, edge)
    return color


class Plates(Sheet):
    """The sheet of this pack: shelves left of the stone's picture, then under it."""

    def lay(self):
        x, y, high, pad = 0, 0, 0, 2 * self.BLEED
        for name, (w, h, _) in sorted(self.jobs.items(), key=lambda j: (-j[1][1], j[0])):
            right = STONE_AT if y < 256 else SIZE
            if x + w + pad > right:
                x, y, high = 0, y + high, 0
                right = STONE_AT if y < 256 else SIZE
            assert x + w + pad <= right and y + h + pad <= SIZE, f"no room for {name}: {w} by {h} at {y}"
            self.at[name] = (x + self.BLEED, y + self.BLEED, w, h)
            x, high = x + w + pad, max(high, h + pad)
        return y + high

    def picture(self, old):
        out = np.full((SIZE, SIZE, 3), [70, 66, 52.0])
        out[:256, STONE_AT:] = np.asarray(old.convert("RGB"))[:256, 512:768]
        for name, (x, y, w, h) in self.at.items():
            b = self.BLEED
            t, s = np.mgrid[-b:h + b, -b:w + b] + 0.5
            out[y - b:y + h + b, x - b:x + w + b] = self.jobs[name][2](np.clip(s / w, 0, 1), np.clip(t / h, 0, 1))
        return Image.fromarray(np.rint(np.clip(out, 0, 255)).astype("u1"))


class Plane(Craft):
    """Parts that also know their bone, and their light where it isn't worked out: what only shows with the bay open."""

    def __init__(self, sheet, fine):
        super().__init__(sheet, fine == 0)
        self.fine, self.bone, self.shade = fine, 1, None
        self.held = []

    def add(self, *a, **k):
        had = len(self.p)
        super().add(*a, **k)
        self.held += [(self.bone, self.shade)] * (len(self.p) - had)

    def pick(self, *each):
        """The value for this copy, finest first."""
        return each[min(self.fine, len(each) - 1)]

    def on(self, bone, shade=None):
        self.bone, self.shade = bone, shade


# ---------------------------------------------------------------- the aircraft

#        back, half width, top, bottom: a deep, narrow body with flat sides
HULL = loft([(0.0, 0.03, 0.84, 0.76), (0.05, 0.25, 1.04, 0.55), (0.2, 0.43, 1.25, 0.35), (0.5, 0.56, 1.45, 0.19), (1.0, 0.65, 1.60, 0.07),
             (1.76, 0.70, 1.70, 0.01), (2.4, 0.715, 1.77, 0), (3.6, 0.725, 1.84, 0), (4.6, 0.725, 2.03, 0), (8.7, 0.725, 2.04, 0),
             (9.6, 0.715, 2.02, 0.01), (10.8, 0.69, 1.97, 0.08), (11.8, 0.65, 1.91, 0.19), (13.8, 0.55, 1.78, 0.50), (15.3, 0.42, 1.66, 0.84),
             (15.75, 0.36, 1.60, 0.95), (15.95, 0.27, 1.53, 1.04), (16.13, 0.03, 1.31, 1.25)], 2.9)
ENGINE = 2.93  # From the middle of the hull to a propeller's shaft.
HUB = np.array([K * ENGINE, Y(3.5), Z(0.87)])
CASE = HUB + [0, 0.45, 0]  # What the cowling's rows count from.
REACH = 3.45
SEAT = np.array([0, Y(10.3), Z(1.95)])
FIN = 3.36


def lead(a):
    return Y(np.interp(np.abs(a) / K, [0, 2.93, 3.9, 9.7, 10.3], [5.25, 5.35, 5.55, 6.15, 6.25]))


def trail(a):
    return Y(np.interp(np.abs(a) / K, [0, 0.7, 2.3, 3.7, 9.7, 10.3], [9.2, 9.2, 9.05, 8.77, 7.84, 7.74]))


def bend(a):
    """The gull: up to the engines, then all but level."""
    return Z(np.interp(np.abs(a) / K, [0, ENGINE, 10.3], [1.25, 1.49, 1.44]))


def hull(m):
    line = lambda y: Z(np.interp(np.asarray(y), Y([16.2, 13.5, 9, 1.8, 0]), [1.2, 1.08, 0.92, 0.88, 0.86]))
    joints = Y([15.3, 13.2, 11.4, 9.35, 8.3, 5.4, 4.5, 2.3])

    def flank(rgb, p, s, t):
        x, y, z = np.moveaxis(p, -1, 0)
        # Shade under the wing's root, and at the foot of the cockpit.
        rgb = rgb * (1 - 0.4 * np.exp(-np.abs(z - Z(1.02)) / 0.4) * step(Y(9.3), Y(8.8), y) * step(Y(5.0), Y(5.5), y))[..., None]
        box = np.maximum(np.abs(y - Y(12.5)) - 0.42, np.abs(z - Z(1.28)) - 0.36)
        rgb = over(rgb, OLIVE * 0.72, step(0.2, 0.12, box))
        rgb = over(rgb, [48, 62, 70], step(0.03, -0.03, box))
        rgb = over(rgb, [150, 170, 176], step(0.0, -0.08, box) * np.exp(-((y - Y(12.45) + 0.6 * (z - Z(1.28))) / 0.12) ** 2))
        # The crew's hatches underneath, and the walkway that boots have worn on the back.
        for d in (3.3, 10.9):
            hatch = np.maximum(np.abs(y - Y(d)) - 0.75, (0.93 - t) * 9)
            rgb = seam(rgb, hatch, 0.07, 0.4, 0.1)
        rgb = over(rgb, OLIVE_PALE, 0.16 * step(0.2, 0.05, t) * step(Y(9.4), Y(9.0), y) * step(Y(4.4), Y(5.0), y))
        # Oil and dirt run back along the belly from the bay.
        return over(rgb, [70, 62, 50], 0.35 * step(0.82, 0.97, t) * step(Y(13.5), Y(8.6), y) * step(Y(8.2), Y(8.7), y))

    back, front = 15.75, 1.76
    rows = m.pick([15.75, 15.3, 14.5, 13.6, 12.6, 11.6, 10.7, 9.7, 9.0, 8.3, 7.3, 6.4, 5.4, 4.9, 4.4, 3.7, 3.0, 2.4, 1.76],
                  [15.75, 13.8, 11.7, 9.6, 8.3, 5.4, 4.5, 3.4, 1.76], [15.75, 13.6, 10.4, 6, 1.76])
    side = m.pick([SILL, 0.78, 0.7, 0.62, 0.54, 0.46, 0.38, 0.3, 0.2, 0.1], [SILL, 0.68, 0.5, 0.32, 0.16], [0.75, 0.5, 0.25])
    t = np.array([-1] + [-v for v in side] + [0] + side[::-1] + [1])
    own = lambda d0, d1: lambda s: HULL.share(mix(Y(d0), Y(d1), s))
    a, b = float(HULL.share(Y(back))), float(HULL.share(Y(front)))
    paint = fuselage_paint(HULL, line, 211, joints, OLIVE, GREY, flank, OLIVE_PALE)
    y = Y(rows)
    holed = m.fine < 2
    skip = (lambda i, j: j in (0, len(t) - 2) and y[i] > Y(BAY[1]) - 0.01 and y[i + 1] < Y(BAY[0]) + 0.01) if holed else None
    m.skin("hull", HULL, HULL.share(y), t, (25.2 * 30, 168), lambda s, t: paint(own(back, front)(s), t),
           lambda s, t: ((s - a) / (b - a), np.abs(t)), skip, 50, 60)

    # The nose: panes all round but for the metal floor under the bombardier, and a flat clear pane to aim through.
    hoops = Y([0.16, 0.62, 1.16, 1.72])

    def panes(s, t):
        p = HULL(own(front, 0)(s), t)
        r = np.maximum(np.hypot(p[..., 0], p[..., 2] - Z(0.8)), 0.05)
        ribs = np.abs(near_to(t, (0.0, 0.2, 0.4, 0.6))) * PI * r
        bars = np.minimum(np.abs(near_to(p[..., 1], hoops)), np.where(p[..., 1] < hoops[0], ribs, 9)) * 1.25
        rgb = glazing(1.4 * (t - 0.42), p[..., 1], bars, OLIVE * 1.2, 3, -0.2)
        floor = tone(GREY, p[..., 1], 6 * t, 221, 0.1)
        floor = rivets(seam(floor, near_to(p[..., 1], hoops[1:3])), 6 * t, np.abs(near_to(p[..., 1], hoops[1:3])) - 0.2, 0.4)
        return mix(rgb, floor, (step(0.6, 0.615, t) * step(hoops[0] + 0.05, hoops[0], p[..., 1]))[..., None])
    rows = m.pick([1.76, 1.4, 1.0, 0.7, 0.45, 0.25, 0.1, 0.03, 0.0], [1.76, 1.0, 0.45, 0.1, 0], [1.76, 0.6, 0])
    t2 = around(m.pick(10, 5, 4))
    m.skin("nose", HULL, HULL.share(Y(rows)), t2, (3.2 * 46, 150), panes, lambda s, t: ((s - b) / (1 - b), np.abs(t)), None, 60, 210)

    # A clear cone for the man who watches behind.
    def cone(s, t):
        p = HULL(own(16.13, back)(s), t)
        bars = np.minimum(np.abs(p[..., 1] - Y(back + 0.03)), np.abs(near_to(t, (0, 0.33, 0.67, 1))) * 1.9 + 0.09)
        return glazing(1.6 * (t - 0.4), p[..., 1], bars, OLIVE * 1.15, 5, 0.1)
    m.skin("cone", HULL, HULL.share(Y(m.pick([16.13, 16.08, 15.95, 15.75], [16.13, 15.95, 15.75], [16.13, 15.75]))), t2, (24, 52), cone,
           lambda s, t: (s / a, np.abs(t)), None, 60, 210)

    # The cockpit steps up from the nose, and its roof runs on into the back.
    cabin = loft([(2.12, 0.34, 1.74, 1.5), (2.5, 0.54, 1.95, 1.4), (2.86, 0.60, 2.13, 1.35), (3.7, 0.60, 2.15, 1.35), (4.1, 0.57, 2.11, 1.4),
                  (4.75, 0.42, 2.03, 1.5)], 3.0)
    marks = Y([4.08, 3.42, 2.88, 2.2])

    def bars(s, t):
        y, a = mix(Y(4.75), Y(2.12), s), np.abs(2 * t - 1)
        # Two overhead panes with a broad spar between them, two side panes, and a windscreen in four.
        posts = np.minimum(np.abs(a - 0.5) * 2.6, np.where(y > marks[2], np.abs(a) * 2.6, 9))
        return np.minimum(np.minimum(np.abs(near_to(y, marks)), posts), np.abs(0.93 - a) * 2.6) * 1.35

    def roof(rgb, s, t):
        y, a = mix(Y(4.75), Y(2.12), s), np.abs(2 * t - 1)
        metal = np.maximum(step(marks[0], marks[0] - 0.05, y), step(0.93, 0.95, a))
        spar = step(0.15, 0.12, a) * step(marks[2] + 0.05, marks[2], y)
        return mix(rgb, tone(OLIVE, y, 4 * t, 225), np.maximum(metal, spar)[..., None])
    rows = m.pick([4.75, 4.4, 4.1, 3.7, 3.25, 2.86, 2.65, 2.45, 2.12], [4.75, 4.1, 2.86, 2.45, 2.12], [4.75, 3.9, 2.86, 2.12])
    m.skin("cabin", cabin, cabin.share(Y(rows)), np.linspace(-0.5, 0.5, m.pick(13, 7, 5)), (4.8 * 32, 110),
           canopy_paint(bars, OLIVE * 1.2, 7, 0.2, roof), lambda s, t: (s, t + 0.5), None, 40, 210)

    # What stands on the back: the direction finder's pod and a mast.
    m.sheet.ask("small", (24, 24), plain(OLIVE * 0.95, 229))
    if m.fine == 0:
        m.turned("small", (0, Y(5.55), Z(2.17)), (0, 1, 0), [(-0.62, 0), (-0.45, 0.17), (0, 0.27), (0.38, 0.2), (0.55, 0)], 8,
                 lambda k, a: (0.2 + 0.15 * k, 0.5 + 0.3 * np.sin(a)), 60, 60)
        m.bar("small", (0, Y(5.55), Z(2.0)), (0, Y(5.55), Z(2.12)), (0.14, 0.05))
        m.bar("small", (0, Y(7.6), Z(2.0)), (0, Y(7.72), Z(2.42)), (0.1, 0.05), taper=0.6, cap=True)
    m.sheet.ask("dark", (12, 12), plain(DARK * 1.1, 227, 0.05))
    if m.fine < 2:
        m.bar("dark", (0.1, Y(0.25), Z(0.95)), (0.1, Y(-0.62), Z(0.93)), (0.085, 0.085), (1, 0, 0), sides=m.pick(5, 3), cap=True)
    if m.fine == 0:
        m.bar("dark", (-0.42, Y(0.55), Z(0.62)), (-0.42, Y(-0.1), Z(0.61)), (0.08, 0.08), (1, 0, 0), sides=5, cap=True)


def turret(m):
    m.on(TURRET)

    def ball(s, t):
        ribs = np.abs(near_to(t, (0.0, 0.25, 0.5, 0.75, 1.0))) * 3.4 * (1.08 - s)
        rgb = glazing(1.6 * (t - 0.5), 3 * s, np.minimum(ribs, np.minimum(np.abs(s - 0.52) * 2.3, np.abs(s - 0.13) * 2.3)) * 1.2, OLIVE * 1.2, 9, 0.18)
        return mix(rgb, tone(OLIVE, 3 * t, 2 * s, 231), step(0.13, 0.1, s)[..., None])
    m.sheet.ask("ball", (52, 78), ball)
    rows, look = m.pick(([(0, 1.0), (0.3, 1.0), (0.62, 0.9), (0.9, 0.66), (1.06, 0.36), (1.12, 0)], [0, 0.2, 0.42, 0.66, 0.85, 1]),
                        ([(0, 1.0), (0.5, 0.95), (0.95, 0.6), (1.12, 0)], [0, 0.34, 0.72, 1]), ([(0, 1.0), (0.7, 0.85), (1.12, 0)], [0, 0.5, 1]))
    m.turned("ball", SEAT, (0, 0, 1), rows, m.pick(16, 8, 6), strip_spot(look), 60, 210)
    for x in (0.3, -0.3) if m.fine < 2 else (0,):
        m.bar("dark", SEAT + [x, -0.55, 0.5], SEAT + [x, -2.75, 0.78], (0.1, 0.1), (1, 0, 0), sides=m.pick(5, 3), cap=True)
    m.on(1)


def bay(m):
    """The hollow of the bay, and its two doors. The far copy keeps its belly shut."""
    if m.fine == 2:
        return
    ends = np.array([Y(BAY[1]), Y(BAY[0])])
    rim = HULL(HULL.share(ends), SILL)
    w, low, high = rim[0, 0], rim[:, 2].mean(), Z(0.98)

    def inside(s, t):
        rgb = tone(PRIMER, 5 * s, 4 * t, 271, 0.12)
        rgb = seam(rgb, near_to(s, (0.02, 0.18, 0.34, 0.5, 0.66, 0.82, 0.98)) * 5.2, 0.12, 0.5, 0.25)
        return rgb * (1 - 0.45 * t)[..., None]
    m.sheet.ask("bay", (90, 40), inside)
    middle = np.array([0, ends.mean(), (low + high) / 2])
    m.on(1, 0.42)
    walls = [((-w, 0), (w, 0), high, high), ((w, 0), (w, 1), low, high), ((-w, 0), (-w, 1), low, high)]
    box = lambda x, k, z: np.array([x, ends[k], z])
    for quad in ([box(-w, 0, high), box(-w, 1, high), box(w, 1, high), box(w, 0, high)],
                 *[[box(x, 0, low), box(x, 1, low), box(x, 1, high), box(x, 0, high)] for x in (w, -w)],
                 *[[box(-w, k, low), box(w, k, low), box(w, k, high), box(-w, k, high)] for k in (0, 1)]):
        q = np.array(quad)
        out = q + 2 * (q.mean(0) - middle)
        m.add(q, [(0, 1, 2), (0, 2, 3)], "bay", [(0, 0), (1, 0), (1, 0.9), (0, 0.9)], np.repeat([out.mean(0)], 4, 0), 20, 15)

    # The doors carry on the hull's own curve and paint.
    a, b = float(HULL.share(Y(15.75))), float(HULL.share(Y(1.76)))
    y = np.linspace(*ends, m.pick(4, 2))
    for bone, side in zip(DOORS, (1, -1)):
        t = np.linspace(SILL, 1, m.pick(4, 2)) * side
        S, T = np.meshgrid(HULL.share(y), t, indexing="ij")
        p = HULL(S, T).reshape(-1, 3)
        n = len(t)
        f = [q for i in range(len(y) - 1) for j in range(n - 1) for k in [i * n + j] for q in ((k, k + 1, k + n + 1), (k, k + n + 1, k + n))]
        st = np.stack([(S - a) / (b - a), np.abs(T)], -1).reshape(-1, 2)
        m.on(bone)
        m.add(p, f, "hull", st, p + [0, 0, 3], 50, 60)
        m.on(bone, 0.6)
        look = np.stack([(p[:, 1] - ends[0]) / np.ptp(ends), 0.3 + 0.4 * np.abs(p[:, 0]) / w], -1)
        m.add(p + [0, 0, 0.07], f, "bay", look, p - [0, 0, 3], 50, 20)
    m.on(1)


def bombs(m):
    """Four of 500 lb, in every copy: they fall where anyone can see them."""
    def shell(s, t):
        rgb = tone(OLIVE * 0.6, 4 * s, 2 * t, 281, 0.12)
        return over(rgb, YELLOW, step(0.018, 0.01, np.abs(s - 0.8)))
    m.sheet.ask("bomb", (64, 20), shell)
    rows = m.pick([(-1.02, 0.14), (-0.55, 0.3), (0.45, 0.33), (0.9, 0.22), (1.13, 0)], [(-0.9, 0.16), (0.3, 0.33), (1.13, 0)], [(-1.6, 0.36), (0.3, 0.52), (1.5, 0)])  # Larger than life far off, or they are lost.
    for k, bone in enumerate(BOMBS):
        m.on(bone, 0.85)
        at = home(k)
        m.turned("bomb", at, AHEAD, rows, m.pick(8, 5, 4), lambda i, a: (np.clip((rows[i][0] + 1.35) / 2.5, 0, 1), 0.5 + 0.4 * np.sin(a)), 50, 60)
        for q in range(m.pick(4, 1, 0)):
            u = np.array([np.cos(q * PI / 2 + PI / 4), 0, np.sin(q * PI / 2 + PI / 4)])
            fin = [at + r * u + y * AHEAD for r, y in ((0.08, -0.7), (0.42, -1.0), (0.42, -1.35), (0.08, -1.35))]
            if m.fine:
                fin = [at + r * u + y * AHEAD for r, y in ((-0.42, -0.85), (0.42, -0.85), (0.42, -1.35), (-0.42, -1.35))]
            v = np.cross(u, AHEAD)
            m.add(fin, [(0, 1, 2), (0, 2, 3)], "bomb", [(0.3, 0.5), (0.2, 0.7), (0.05, 0.7), (0.05, 0.5)], np.array(fin) - v, 20, 60)
    m.on(1)


def home(k):
    """Where a bomb hangs: the forward pair first."""
    return np.array([(0.36, -0.36)[k % 2], Y((6.15, 7.55)[k // 2]), Z(0.5)])


def wings(m):
    tip = lambda a, start, end: np.sqrt(np.maximum(1 - np.clip((a - start) / (end - start), 0, 1) ** 2.3, 0))

    def edges(a):
        a = np.asarray(a, float)
        back, front, r = trail(a), lead(a), tip(a, K * 9.55, K * 10.3)
        mid, h = mix(back, front, 0.55), front - back
        return mid - 0.55 * h * r, mid + 0.45 * h * r

    metre = lambda a: a / K

    def work(rgb, a, y, c, edge, top):
        """Flaps, ailerons with their tabs, the soot of the exhausts, and boots' wear beside the hull."""
        u = metre(a)
        hinge = (c - 0.76) * 4.5
        rgb = seam(rgb, np.where(u < 9.6, hinge, 9), 0.08, 0.42, 0.16)
        for at in (1.0, 2.2, 3.72, 6.1, 9.6):
            rgb = seam(rgb, np.where(c > 0.75, a - K * at, 9), 0.09, 0.5, 0.12)
        tab = np.maximum(np.abs(u - 7.1) - 0.55, (0.91 - c) * 3)
        rgb = seam(rgb, tab, 0.07, 0.4, 0.1)
        side = np.abs(a - K * ENGINE)
        out = a - K * ENGINE
        rgb = over(rgb, [62, 56, 46], 0.4 * np.exp(-((out - K * 0.5) / 0.3) ** 2) * step(0.1, 0.5, c) * (1 if top else 0.6))
        rgb = rgb * (1 - 0.2 * np.exp(-np.maximum(side - K * 0.6, 0) / 0.2) * step(0.25, 0.1, c) - 0.2 * np.exp(-np.maximum(a - K * 0.72, 0) / 0.3))[..., None]
        if top:
            rgb = over(rgb, OLIVE_PALE, 0.2 * step(1.35, 1.1, u) * step(0.72, 0.6, c))
        # Fuel fillers.
        for q, v in ((4.4, 0.35), (1.6, 0.4)):
            rgb = seam(rgb, np.hypot(a - K * q, (c - v) * 5.5) - 0.2, 0.06, 0.4, 0.1)
        return rgb
    ribs = K * np.array([2.2, 3.72, 5.3, 6.9, 8.3, 9.55])
    top = panels(OLIVE, OLIVE_PALE, 231, ribs, (0.14, 0.45), lambda *q: work(*q, True))
    under = panels(GREY, GREY_PALE, 233, ribs, (0.14, 0.45), lambda *q: work(*q, False))
    stations = K * np.array(m.pick([0.55, 1.4, 2.2, ENGINE, 3.7, 5.0, 6.6, 8.2, 9.55, 9.8, 10.0, 10.14, 10.24, 10.29, 10.2995],
                                   [0.55, ENGINE, 9.55, 10.05, 10.24, 10.298], [0.55, ENGINE, 9.55, 10.15, 10.297]))
    m.wing("wing", lambda a, y, h: np.stack([a, y, bend(a) + h], -1), K * 10.3, edges,
           lambda a: np.interp(metre(a), [0, ENGINE, 10.3], [1.02, 0.92, 0.27]), stations, (top, under), 27, crease=55, gloss=50, root=K * 0.55,
           chord=m.pick([1, 0.76, 0.5, 0.28, 0.13, 0.045, 0.01, 0], [1, 0.5, 0.12, 0], [1, 0.4, 0]))
    if m.fine == 0:
        # The probe on the left wing.
        x = K * 7.7
        m.bar("small", (x, lead(x) - 0.3, bend(x) - 0.12), (x, lead(x) + 1.5, bend(x) - 0.2), (0.045, 0.045), (1, 0, 0), sides=4, cap=True)

    def elevator(rgb, a, y, c, edge):
        rgb = seam(rgb, y - Y(14.85), 0.09, 0.55, 0.2)
        return seam(rgb, np.maximum(np.abs(a - K * 1.3) - 0.8, y - Y(15.3)), 0.06, 0.35, 0.1)

    def tail(a):
        u = metre(np.asarray(a, float))
        return Y(np.interp(u, [0, 2.75, 3.4], [15.55, 15.55, 15.25])), Y(np.interp(u, [0, 3.4], [13.55, 14.05]))
    m.wing("tail", lambda a, y, h: np.stack([a, y, Z(1.68) + h], -1), K * 3.4, tail, lambda a: 0.42 - 0.02 * a, K * np.array(m.pick([0, 1.4, 2.75, 3.4], [0, 3.4])),
           (panels(OLIVE, OLIVE_PALE, 251, K * np.array([0.7, 1.9]), (), elevator), None), 24, gloss=50, chord=m.pick([1, 0.55, 0.25, 0.06, 0], [1, 0.3, 0]))

    # Two square-shouldered fins, one at each end of it.
    tall = 2.55 * K

    def fin(a):
        q = np.clip(np.abs(a / tall * 2 - 1), 0, 1)
        r = np.maximum(1 - q**7, 0) ** 0.42
        back, front = Y(15.76 - 0.03 * a / K), Y(14.0 + 0.16 * a / K)
        mid = mix(back, front, 0.42)
        return mix(mid, back, r), mix(mid, front, r)

    def fin_paint(a, y, c, edge):
        rgb = tone(OLIVE, y, a, 261)
        rgb = rivets(seam(rgb, y - Y(15.02), 0.09, 0.55, 0.25), a, np.abs(y - Y(15.02)) - 0.24)
        for h in (0.95, 1.75):
            rgb = seam(rgb, np.where(y > Y(15.02), a - K * h, 9), 0.05, 0.22, 0.08)
        tab = np.maximum(np.abs(a - K * 1.0) - 0.75, y - Y(15.55))
        rgb = seam(rgb, tab, 0.07, 0.4, 0.1)
        return worn(rgb, edge, OLIVE_PALE, 265, y, a, 0.22, 0.6)
    a = tall * np.array(m.pick([0.002, 0.02, 0.06, 0.13, 0.3, 0.7, 0.87, 0.94, 0.98, 0.998], [0.006, 0.09, 0.91, 0.994], [0.01, 0.1, 0.9, 0.99]))
    m.wing("fin", lambda a, y, h: np.stack([K * FIN + h, y, Z(0.71) + a], -1), tall, fin, lambda a: 0.3 + 0 * a, a, (fin_paint, None), 26, gloss=50,
           chord=m.pick([1, 0.5, 0.2, 0.05, 0], [1, 0.3, 0]))


def engines(m):
    """Two radials of fourteen cylinders in short round cowlings, each nacelle hung under the wing and drawn out behind it."""
    pod = loft([(4.85, 0.64, 1.52, 0.20), (5.6, 0.66, 1.50, 0.12), (6.8, 0.64, 1.42, 0.10), (7.9, 0.53, 1.28, 0.20), (8.8, 0.34, 1.10, 0.38),
                (9.5, 0.15, 0.92, 0.58), (9.92, 0.02, 0.80, 0.74)], 2.15)
    shift = np.array([HUB[0], 0, 0])

    def paint(s, t):
        p = pod(s, t)
        y, z = p[..., 1], p[..., 2]
        rgb = mix(tone(GREY, y, 5 * t, 242), tone(OLIVE, y, 5 * t, 241), step(Z(0.62), Z(0.68), z)[..., None])
        for d in (5.75, 7.0, 8.75):
            rgb = rivets(seam(rgb, y - Y(d), 0.07, 0.4), 5 * t, np.abs(y - Y(d)) - 0.24)
        # The wheel's two doors.
        door = np.maximum(np.abs(y - Y(7.2)) - 2.1, (0.72 - t) * 4)
        rgb = seam(seam(rgb, door, 0.09, 0.5), np.where(door < 0, (1 - t) * 4, 9), 0.09, 0.5)
        # Exhaust burns back along the flank.
        return over(rgb, [56, 46, 38], 0.62 * np.exp(-((t - 0.42) / 0.12) ** 2) * step(Y(8.6), Y(5.2), y))
    rows = m.pick([9.92, 9.7, 9.3, 8.8, 8.2, 7.5, 6.6, 5.7, 4.85], [9.92, 9.1, 7.8, 6.2, 4.85], [9.92, 8.2, 4.85])
    m.skin("pod", lambda s, t: pod(s, t) + shift, pod.share(Y(rows)), around(m.pick(8, 4, 4)), (9.2 * 26, 84), paint, fold, None, 60, 50, mirror=True)

    r = 0.705 * K
    profile = [(-3.12, r * 0.88), (-3.06, r * 1.045), (-2.45, r * 1.0), (-1.7, r), (-1.35, r * 0.955), (-1.12, r * 0.86), (-1.04, r * 0.76), (-1.12, r * 0.7), (-1.5, r * 0.68)]
    look = [0, 0.03, 0.29, 0.6, 0.76, 0.87, 0.92, 0.96, 1]

    def cowl(s, t):
        rgb = tone(METAL_PALE, 3 * s, 4.2 * t, 243, 0.09)
        flap = tone(OLIVE, 3 * s, 4.2 * t, 245)
        rgb = mix(rgb, seam(flap, near_to(t * 10, np.arange(11)) * 0.42, 0.06, 0.6), step(0.3, 0.28, s)[..., None])
        rgb = seam(rgb, (s - 0.29) * 2.3, 0.07, 0.7)
        rgb = rivets(seam(rgb, (s - 0.7) * 2.3, 0.05, 0.4), 4.2 * t, np.abs(s - 0.7) * 2.3 - 0.17)
        rgb = np.where((s > 0.3)[..., None], seam(rgb, near_to(t, (0.27, 0.73)) * 4.2, 0.055, 0.4), rgb)
        soil = 0.5 + 0.5 * np.sin(23 * t + 9 * s)
        rgb = over(rgb, [96, 84, 70], 0.16 * soil * step(0.75, 0.3, s))
        rgb = over(rgb, [240, 238, 230], 0.6 * np.exp(-((s - 0.84) / 0.04) ** 2))
        return over(rgb, DARK * 0.55, step(0.92, 0.965, s))
    m.sheet.ask("cowl", (92, 130), cowl)
    keep = m.pick(range(9), (0, 1, 5, 6, 8), (0, 1, 3, 6, 8))
    sides = m.pick(24, 10, 8)
    m.turned("cowl", CASE, AHEAD, [profile[i] for i in keep], sides, strip_spot([look[i] for i in keep]), 50, 85, mirror=True)

    def face(s, t):
        """Seven cylinders in front, seven more between them, finned, with their rods and a pale gear case."""
        x, y = 2 * s - 1, 2 * t - 1
        rr, a = np.hypot(x, y), np.arctan2(x, -y)
        rgb = np.broadcast_to(DARK * 0.45, rr.shape + (3,))
        for turn, lit in ((0.5, 0.42), (0, 1.0)):
            k = np.abs((a * 7 / (2 * PI) + turn) % 1 - 0.5) * 2 * rr
            fins = 0.72 + 0.28 * np.sin(rr * 85)
            rgb = over(rgb, (np.array([158, 150, 136.0]) * lit)[None, None] * fins[..., None], step(0.42, 0.34, 0.95 * rr - k + 0.05) * step(0.36, 0.42, rr))
        return over(rgb, METAL * 0.9, step(0.36, 0.33, rr)) * (1 - 0.6 * step(0.8, 1.0, rr))[..., None]
    m.sheet.ask("engine", (84, 84), face)
    m.turned("engine", CASE, AHEAD, [(-1.62, r * 0.72), (-1.5, 0)], sides, disc_spot([1, 0]), 40, 60, mirror=True)
    m.sheet.ask("boss", (20, 20), plain(METAL * 0.8, 247))
    if m.fine == 0:
        for i in range(7):
            b = 2 * PI * i / 7
            u, v = np.array([np.sin(b), 0, np.cos(b)]), np.array([np.cos(b), 0, -np.sin(b)])
            q = [CASE + q * u + side * w * v + [0, y, 0] for q, w in ((0.34, 0.13), (0.86, 0.19)) for side, y in ((-1, -1.58), (0, -1.16), (1, -1.58))]
            st = [(0.5 + 0.5 * (q * np.sin(b) + side * w * np.cos(b)), 0.5 - 0.5 * (q * np.cos(b) - side * w * np.sin(b)))
                  for q, w in ((0.42, 0.1), (0.9, 0.13)) for side in (-1, 0, 1)]
            m.add(q, [(0, 1, 4), (0, 4, 3), (1, 2, 5), (1, 5, 4), (3, 4, 5)], "engine", st, np.repeat([CASE + 0.6 * u - [0, 3, 0]], 6, 0), 20, 60, mirror=True)
    # The gear case, and the round dome of the hub that turns the blades.
    rows = m.pick([(-1.11, 0.46), (-0.8, 0.42), (-0.5, 0.26), (-0.18, 0.24), (-0.16, 0.34), (0.18, 0.34), (0.24, 0.24), (0.44, 0.21), (0.55, 0.0)],
                  [(-1.11, 0.44), (-0.5, 0.26), (-0.16, 0.34), (0.25, 0.3), (0.55, 0)], [(-1.11, 0.4), (0.2, 0.32), (0.55, 0)])
    m.turned("boss", HUB, AHEAD, rows, m.pick(10, 5, 5), lambda k, a: (0.5 + 0.4 * np.sin(a), 0.1 + 0.8 * k / len(rows)), 50, 110, mirror=True)
    m.sheet.ask("blade", (18, 74), blade_paint(np.array([58, 57, 56.0]), YELLOW, 249))
    for side in (1, -1):
        m.blades("blade", HUB * [side, 1, 1], REACH, 3, 0.36, np.radians(12), 0.24)

    # The air scoop on top of each cowling.
    if m.fine < 2:
        lid = loft([(4.0, 0.15, 1.72, 1.45), (4.15, 0.17, 1.76, 1.45), (4.8, 0.17, 1.76, 1.4), (5.6, 0.08, 1.62, 1.4)], 3.2)

        def scoop(s, t):
            return over(tone(METAL_PALE * 0.95, 3 * s, 2 * t, 291, 0.1), OLIVE, step(0.66, 0.6, s))
        t = np.linspace(-0.5, 0.5, m.pick(7, 4))
        m.skin("scoop", lambda s, t: lid(s, t) + shift, lid.share(Y(m.pick([5.6, 5.2, 4.8, 4.15, 4.0], [5.6, 4.8, 4.0]))), t, (52, 26), scoop,
               lambda s, t: (s, t + 0.5), None, 50, 80, mirror=True)
        lip = lid(1.0, t) + shift
        m.add(np.concatenate([lip, [lip.mean(0) - [0, 0.15, 0.1]]]), [(j, j + 1, len(t)) for j in range(len(t) - 1)], "dark", np.full((len(t) + 1, 2), 0.5),
              np.repeat([lip.mean(0) - [0, 5, 0]], len(t) + 1, 0), 20, 10, mirror=True)


# ---------------------------------------------------------------- movement

def spin(axis, degrees):
    a = np.radians(degrees)
    x, y, z = axis
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0.0]])
    return np.eye(3) + np.sin(a) * k + (1 - np.cos(a)) * k @ k


def about(turn, at, shift=(0, 0, 0)):
    m = np.eye(4)
    m[:3, :3], m[:3, 3] = turn, np.asarray(at) - turn @ np.asarray(at) + shift
    return m


HELD = np.array([0, -1.0, 22.4])  # The tip of the stand.
SWEEP = [0, 12, 22, 24, 24, 23, 12, -4, -16, -20, -20, -12]  # The gunner's watch, in degrees: he looks, holds, and looks across.


def flown(nose=0.0, right=0.0, yaw=0.0, shift=(0, 0, 0)):
    """The aircraft turned about the stand's tip: nose up, right wing down, nose to its left."""
    return about(spin((0, 0, 1), yaw) @ spin((1, 0, 0), nose) @ spin((0, 1, 0), right), HELD, shift)


def keyed(s, keys):
    return curve(np.array([s]), keys)[0]


def drop(k, s):
    """A bomb's own movement away from the aircraft at a share of the strike: its place, how far it has tipped, and its size."""
    late = s - HIT - 0.04 * k
    if late <= 0:
        return None
    g, ahead = 470.0, 34.0 + 7 * k
    fall = 0.5 * g * late**2
    left = home(k)[2] - fall
    size = float(step(-0.6, 1.6, left))
    return np.array([0, ahead * late, -fall]), -np.degrees(np.arctan2(g * late, ahead + 22)) * float(step(0, 0.14, late)), size


def poses(points):
    """Every row: rest, the bomb run, the loss, then the turret's watch. `points` are those of the finest copy's hull and wings."""
    out = np.tile(np.eye(4), (1 + STRIKE + FALL + WAIT, BONES, 1, 1))
    hinge = [HULL(HULL.share(Y(BAY[0])), SILL * side) for side in (1, -1)]
    gone = np.eye(4)

    def rest(row, body, door=0.0, sweep=0.0):
        row[1:] = body
        row[TURRET] = body @ about(spin((0, 0, 1), sweep), SEAT)
        for bone, at, side in zip(DOORS, hinge, (1, -1)):
            row[bone] = body @ about(spin((0, 1, 0), -side * door), at)

    # A little back, then a level run with the doors open; lighter by four bombs it lifts, and banks away as they close.
    #        share, ahead, up, nose up, right wing down, yaw
    path = [(0, 0, 0, 0, 0, 0), (0.1, -0.9, 0.1, 1.5, 0, 0), (0.24, 1.4, -0.5, -3.5, -1, 0), (HIT, 3.0, -0.5, -2.5, 0, 0), (0.47, 3.6, 0.5, 2, 2, 0),
            (0.6, 3.4, 2.1, 9, 17, -3), (0.72, 2.2, 2.4, 7, 25, -5), (0.86, 0.6, 0.9, 1, 9, -1.5), (0.95, 0, 0.05, -0.8, -1.5, 0), (1, 0, 0, 0, 0, 0)]
    doors = [(0, 0), (0.04, 0), (0.22, 84), (0.27, 80), (0.62, 80), (0.84, 0), (1, 0)]
    left = {}
    for i in range(STRIKE):
        s = i / (STRIKE - 1)
        row = out[1 + i]
        fly = lambda s: (lambda y, z, n, r, w: flown(n, r, w, (0, y, z)))(*keyed(s, path))
        body = fly(s)
        rest(row, body, float(keyed(s, doors)[0]), 0)
        for k, bone in enumerate(BOMBS):
            went = drop(k, s)
            if went is None:
                continue
            # It leaves with the aircraft as it was at that moment.
            left.setdefault(k, fly(HIT + 0.04 * k))
            shift, tip, size = went
            at = home(k)
            row[bone] = about(np.eye(3), at, shift) @ left[k] @ about(spin((1, 0, 0), tip) * size, at)
            if size == 0:
                # Spent. The next one is in its place before the bay is seen again.
                row[bone] = body @ about(np.eye(3) * float(step(0.86, 0.97, s)), at)

    # Struck, it lurches and hangs a moment, a wing drops and the nose follows, and it comes down hard on that wing and lies.
    land = 0.58
    end = dict(nose=-19.0, right=-33.0, yaw=24.0)

    def ground(body):
        """How far this pose is above what it would rest on: the stone inside its rim, the land outside it."""
        q = points @ body[:3, :3].T + body[:3, 3]
        return (q[:, 2] - np.where(np.hypot(q[:, 0], q[:, 1]) < 13, 2.77, 0.0)).min()
    slide = np.array([-2.2, 2.6, 0])
    far = ground(flown(**end, shift=slide)) + 0.35
    for i in range(FALL):
        s = i / (FALL - 1)
        q = min(s / land, 1)
        jolt = np.sin(PI * min(s / 0.17, 1)) * (1 if s < 0.17 else 0)
        give = q**2.1
        after = max(s - land, 0) / 0.14
        bounce = np.exp(-2.2 * after) * np.sin(PI * after) if 0 < after < 1 else 0
        body = flown(end["nose"] * q**1.7 + 5 * jolt - 1.5 * bounce, end["right"] * q**1.35 + 9 * jolt + 4.5 * bounce, end["yaw"] * q**1.6,
                     slide * q**1.3 + np.array([0, -0.9 * jolt, 0.5 * jolt + 0.9 * bounce - far * give]))
        low = ground(body)
        if low < -0.35:
            body[2, 3] += -0.35 - low
        rest(out[1 + STRIKE + i], body)

    for i in range(WAIT):
        rest(out[1 + STRIKE + FALL + i], np.eye(4), 0, float(np.interp(i / WAIT * len(SWEEP), np.arange(len(SWEEP) + 1), SWEEP + SWEEP[:1])))
    return out[:, :, :3].astype("<f4")


# ---------------------------------------------------------------- the pack

def measured(craft):
    """The finished near copy, in metres, by the names in `bomber.json`."""
    where = {}
    for p, (name, _), (bone, shade) in zip(craft.p, craft.uv, craft.held):
        where.setdefault(name, []).append((p.reshape(-1, 3) - [0, NOSE, BELLY]) / K * [1, -1, 1])
    at = {name: np.concatenate(p) for name, p in where.items()}
    ext = lambda name, axis, near=None: np.ptp((at[name] if near is None else at[name][near(at[name])])[:, axis])
    shell = np.concatenate([at[n] for n in ("hull", "nose", "cone")])
    wing = np.concatenate([at["wing-top"], at["wing-under"]])
    slab = lambda u: wing[np.abs(wing[:, 0] - u) < 0.02]
    fin = at["fin-top"]
    right = lambda name: at[name][at[name][:, 0] > 0]
    return {
        "length": np.ptp(shell[:, 1]), "span": np.ptp(wing[:, 0]), "hull width": np.ptp(at["hull"][:, 0]), "hull depth": np.ptp(at["hull"][:, 2]),
        "nose glass": at["nose"][:, 1].max(), "windscreen": at["cabin"][:, 1].min(), "wing root front": slab(0.55)[:, 1].min(),
        "wing root back": slab(0.55)[:, 1].max(), "wing tip front": slab(9.55)[:, 1].min(), "wing tip back": slab(9.55)[:, 1].max(),
        "wing rise to engine": slab(ENGINE)[:, 2].mean() - slab(0.55)[:, 2].mean(), "engine from middle": right("blade").mean(0)[0],
        "propeller plane": right("blade")[:, 1].mean(), "propeller": 2 * REACH / K, "cowling front": at["cowl"][:, 1].min(),
        "cowling back": at["cowl"][:, 1].max(), "cowling width": np.ptp(right("cowl")[:, 0]), "nacelle end": at["pod"][:, 1].max(),
        "turret": (at["ball"][:, 1].min() + at["ball"][:, 1].max()) / 2, "turret width": ext("ball", 0), "tail span": np.ptp(fin[:, 0]),
        "tailplane front": at["tail-top"][:, 1].min(), "tailplane back": at["tail-top"][:, 1].max(), "fin height": np.ptp(fin[:, 2]),
        "fin front": fin[:, 1].min(), "fin back": fin[:, 1].max(), "fin top over belly": fin[:, 2].max(),
    }


def check(craft):
    """Sizes within 5% of the real part, and places within 5% of the length."""
    real = json.loads(Path(__file__).with_suffix(".json").read_text())["parts"]
    found = measured(craft)
    assert set(real) == set(found), set(real) ^ set(found)
    bad = []
    for name, want in real.items():
        room = 0.05 * (real["length"]["metres"] if want["is"] == "place" else want["metres"])
        off = found[name] - want["metres"]
        print(f"  {name:22}{want['metres']:7.2f}{found[name]:7.2f}")
        if abs(off) > room:
            bad.append(f"{name}: {found[name]:.2f} for {want['metres']}")
    assert not bad, bad


def shaded(craft, light, rays):
    """Corners, triangles and holds of one copy."""
    p, n, uv, gloss = craft.done()
    bones = np.concatenate([np.full(q.shape[:2], b) for q, (b, _) in zip(craft.p, craft.held)])
    given = np.concatenate([np.full(q.shape[:2], -1.0 if s is None else s) for q, (_, s) in zip(craft.p, craft.held)])
    kind = np.dtype([("v", "V24"), ("bone", "u1"), ("shade", "<f4")])
    v = np.zeros(p.shape[:2], CORNER)
    v["p"], v["uv"] = np.round(p, 4), np.rint(uv / SIZE * 65535)
    v["n"][..., :3], v["extra"][..., 1] = np.rint(127 * n), gloss
    whole = np.zeros(v.size, kind)
    whole["v"], whole["bone"], whole["shade"] = v.reshape(-1).view("V24"), bones.ravel(), given.ravel()
    each, named = np.unique(whole.view(f"V{kind.itemsize}"), return_inverse=True)
    each = np.frombuffer(each.tobytes(), kind)
    v = np.frombuffer(each["v"].tobytes(), CORNER).copy()
    d = v["n"][:, :3] / 127.0
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    free = each["shade"] < 0
    sky = np.where(free, 0.0, each["shade"]).astype(float)
    sky[free] = openness(v["p"][free].astype(float), d[free], light, rays)
    f = named.reshape(-1, 3)
    # A corner buried in another part takes its neighbours' light, or it would drag black out along the face.
    for _ in range(3):
        seen = sky > 0.16
        total, count = np.zeros(len(v)), np.zeros(len(v))
        for a, b in ((0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)):
            np.add.at(total, f[:, a], np.where(seen, sky, 0)[f[:, b]])
            np.add.at(count, f[:, a], seen[f[:, b]])
        sky = np.where(seen | (count == 0), sky, 0.8 * total / np.maximum(count, 1))
    v["n"][:, 3] = np.rint(127 * np.clip(0.2 + 0.86 * sky, 0, 1))
    hold = np.zeros((len(v), 8), "u1")
    hold[:, 0], hold[:, 4] = each["bone"], 255
    return v, f[:, ::-1], hold  # The game's triangles run the other way round.


def source(file):
    return subprocess.check_output(["git", "-C", str(ROOT), "show", f"{SOURCE}:assets/tabletop/unit-bomber/{file}"])


def stands(size):
    """The stone and the stand of each copy. The stand's tip is drawn back, clear of the bay."""
    listed = json.loads(source("manifest.json"))
    v, i = np.frombuffer(source("mesh.v"), CORNER), np.frombuffer(source("mesh.i"), "<u2")
    skin = np.frombuffer(source("skin.v"), "u1").reshape(-1, 8)
    for row in listed["models"]["bomber"]["levels"]:
        (a, n), (b, c) = row["corners"], row["indices"]
        own, hold, f = v[a:a + n].copy(), skin[a:a + n], i[b:b + c].reshape(-1, 3)
        flies = (hold[:, 0] == 1) & (hold[:, 4] == 255)
        keep = np.cumsum(~flies) - 1
        spot = own["uv"] / 65535 * size
        own["uv"] = np.rint((spot + [STONE_AT - 512, 0]) / SIZE * 65535)
        own["p"][:, 1] -= 2.0 * hold[:, 5] / 255.0 * (hold[:, 1] == 1)
        yield own[~flies], keep[f[~flies[f].any(1)]], hold[~flies]


def build(out, rays=48):
    manifest = json.loads(source("manifest.json"))
    size = np.array(manifest["paint"]["size"])
    sheet = Plates()
    crafts = [Plane(sheet, fine) for fine in range(3)]
    for m in crafts:
        for part in (hull, turret, bay, bombs, wings, engines):
            part(m)
    check(crafts[0])
    used = sheet.lay()
    light = np.concatenate([p for p, (_, shade) in zip(crafts[0].p, crafts[0].held) if shade is None])
    solid = np.concatenate([p.reshape(-1, 3) for p, (name, _), (_, shade) in zip(crafts[0].p, crafts[0].uv, crafts[0].held) if shade is None and name != "blade"])
    files, rows, every = {"mesh.v": bytearray(), "mesh.i": bytearray(), "skin.v": bytearray()}, [], []
    base = list(stands(size))
    for craft, (stone, faces, hold) in zip(crafts, base + base[-1:]):
        v, f, own = shaded(craft, light, rays)
        rows.append({"corners": [len(files["mesh.v"]) // 24, len(v) + len(stone)], "indices": [len(files["mesh.i"]) // 2, f.size + faces.size]})
        files["mesh.v"] += v.tobytes() + stone.tobytes()
        files["mesh.i"] += np.concatenate([f.ravel(), faces.ravel() + len(v)]).astype("<u2").tobytes()
        files["skin.v"] += own.tobytes() + hold.tobytes()
        every += [v["p"], stone["p"]]
    every = np.concatenate(every).astype(float)
    move = poses(solid)
    manifest["bones"], manifest["poses"] = BONES, len(move)
    manifest["clips"] = {"strike": {"first": 1, "count": STRIKE, "seconds": 1.0, "hit": HIT}, "fall": {"first": 1 + STRIKE, "count": FALL, "seconds": 0.7},
                         "watch": {"first": 1 + STRIKE + FALL, "count": WAIT, "loop": True, "seconds": 11.0}}
    manifest["models"]["bomber"] = {"high": round(float(every[:, 2].max()), 3), "levels": rows,
                                    "radius": round(float(np.hypot(every[:, 0], every[:, 1]).max()), 3)}
    manifest["paint"]["size"] = [SIZE, SIZE]
    picture = BytesIO()
    sheet.picture(Image.open(BytesIO(source("paint.webp")))).save(picture, "WEBP", quality=manifest["paint"]["quality"], method=6)
    files |= {"paint.webp": picture.getvalue(), "poses.f32": move.tobytes()}
    out = out / "unit-bomber"
    out.mkdir(parents=True, exist_ok=True)
    for file, data in files.items():
        (out / file).write_bytes(data)
        manifest["sha256"][file] = hashlib.sha256(data).hexdigest()
    (out / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")
    print("triangles", [r["indices"][1] // 3 for r in rows], "corners", [r["corners"][1] for r in rows], "bytes", sum(map(len, files.values())),
          "radius", manifest["models"]["bomber"]["radius"], "high", manifest["models"]["bomber"]["high"], "sheet", used)


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--out", type=Path, default=ROOT / "assets/tabletop")
    ask.add_argument("--rough", action="store_true", help="a quick look, with coarse soft shadows")
    ask = ask.parse_args()
    build(ask.out, 8 if ask.rough else 48)
