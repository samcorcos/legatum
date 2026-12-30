#!/usr/bin/env python3
"""Build the 3D map's Early Tank: `assets/tabletop/unit-landship/`.

    python3 tools/art/tabletop/units/landship.py             write the pack
    python3 tools/art/tabletop/units/landship.py --check     rebuild it in memory and compare it with the pack
    python3 tools/art/tabletop/units/landship.py --out DIR   write it somewhere else

A British Mark IV Male of 1917, the rhomboid type on the unit's painting: tracks all the way round its sides, a flat-sided cab, and a
gun in a sponson on each side. `landship-parts.json` has the published sizes and where they come from, and each build is held
against them. Needs NumPy and Pillow. No picture is read but the stone's. `tracked.py` has the belt, the movement and the paint.
"""
import math
import sys

import numpy as np

import tracked as T
from bake import AHEAD, NEAR, OUT, WHOLE, mix, noise3, turned
from tracked import GUN, HATCH, HULL, Part, both, prism, rod

NAME = "landship"
SIZE, QUALITY = (1024, 1024), 88
M = Part.metre = 4.66  # map units to a metre

TRACK = (0.75, 1.27)
PLATE = 0.055  # how thick the belt is
LINKS = 80
# The outside of the track, seen from the left, from the middle of its foot toward the nose and round.
RIM = [(0.0, 0.0), (1.0, 0.0), (2.1, 0.14), (3.1, 0.52), (3.75, 1.04), (4.02, 1.55), (3.80, 1.90), (3.10, 2.06), (1.7, 2.19), (0.0, 2.24),
       (-1.0, 2.17), (-2.3, 1.80), (-3.3, 1.35), (-3.86, 0.98), (-4.025, 0.62), (-3.86, 0.28), (-3.2, 0.09), (-1.8, 0.0)]
CAB = (1.98, 2.80)  # the cab's foot, tail and front
FIRE, GUN_X, GUN_Y = 1.54, 1.70, 1.28
WHEEL_X, ROLLING, PLACES = 1.0, {}, []


def curve(points, per=12):
    """A smooth closed line through some places."""
    p = np.array(points, float)
    n, t = len(p), np.arange(per)[:, None] / per
    out = []
    for k in range(n):
        a, b, c, d = (p[(k + j) % n] for j in (-1, 0, 1, 2))
        out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3))
    out = np.concatenate(out)
    out[:, 1] = np.maximum(out[:, 1], 0)
    return out


def inset(line, by):
    way = np.roll(line, -1, 0) - np.roll(line, 1, 0)
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    return line - by * np.column_stack([way[:, 1], -way[:, 0]])


def belt():
    line = inset(curve(RIM), PLATE + 0.02)
    return T.Belt(line, LINKS, 2, TRACK, PLATE, M)


def rivets(b, a, c, apart, turn=np.eye(3), r=0.029):
    """A row of heads from one place to another, standing out along the third axis of `turn`."""
    a, c = np.asarray(a, float), np.asarray(c, float)
    n = max(int(np.linalg.norm(c - a) / apart), 1)
    for k in range(n + 1):
        b.round([(r, 0), (r * 0.8, 0.012), (0, 0.018)], 7, a + (c - a) * k / n, turn, "steel")


# ---------------------------------------------------------------- hull

def hull(fine):
    b, whole = Part(), fine == WHOLE
    # The body between the tracks: a belly that rises to a blunt nose, a sloped front below the cab, a roof that falls to the tail.
    side = [(-3.30, 0.62), (-2.7, 0.44), (2.35, 0.42), (3.22, 0.78), (3.42, 1.18), (3.30, 1.45), (2.70, 1.84), (-0.95, 1.92), (-3.05, 1.28), (-3.36, 1.02)]
    b.slab(side, -0.80, 0.80, crease=20)
    # The armoured fuel tank low between the horns, and the towing eye below it.
    b.box((1.16, 0.52, 0.56), (0, -3.60, 0.98), fine, bevel=0.02)
    # The cab: flat walls, the front one leaning back a little.
    rear, front = CAB
    foot, head = [(-0.74, rear), (0.74, rear), (0.74, front), (-0.74, front)], [(-0.71, rear + 0.05), (0.71, rear + 0.05), (0.71, front - 0.1), (-0.71, front - 0.1)]
    b.loft(prism(foot, head, 1.70, 2.46), crease=20, wrap=True, ends=(False, True))
    # Two flaps over the vision slots ahead, one on each side.
    lean = turned(0, 7.5)
    for x in (-0.36, 0.36):
        b.box((0.40, 0.05, 0.20), (x, 2.755, 2.24), fine, turn=lean)
        if fine:
            b.box((0.28, 0.02, 0.045), (x, 2.782, 2.22), fine, "dark", 0.004, lean, chart="black")
    if fine:
        side = Part()
        side.box((0.04, 0.34, 0.17), (0.735, 2.40, 2.24), fine)
        side.box((0.02, 0.22, 0.04), (0.756, 2.40, 2.23), fine, "dark", 0.004, chart="black")
        both(b, side)
    # The machine gun in the middle of the cab's front.
    n = 20 if whole else 8 if fine else 5
    b.round([(0.10, 0), (0.075, 0.07), (0, 0.09)], n, (0, 2.78, 1.98), AHEAD, crease=60)
    rod(b, (0, 2.84, 1.98), (0, 3.16, 1.98), 0.034, n, "tube", "iron")
    # The silencer on the roof and its pipe toward the tail.
    b.round([(0, -0.50), (0.12, -0.48), (0.12, 0.48), (0, 0.50)], n, (0.26, 0.92, 2.04), AHEAD, "steel", 50, "rust")
    pipe = [(0.26, 0.45, 2.04), (0.26, -0.95, 2.02), (0.26, -2.75, 1.50)]
    for a, c in zip(pipe, pipe[1:]):
        rod(b, a, c, 0.05, n if fine else 4, "steel", "rust")
    if fine:
        # A hatch on the roof, and the spade box beside the pipe.
        b.box((0.62, 0.70, 0.05), (-0.24, 0.55, 1.915), fine, turn=turned(0, -1.2))
        b.box((0.50, 0.86, 0.17), (-0.30, -1.75, 1.77), fine, "wood", turn=turned(0, 17), chart="wood")
        for x in (-0.55, 0.55):
            b.box((0.05, 0.22, 0.24), (x, -3.92, 0.62), fine, "steel", chart="iron")
    if not whole:
        return b
    flat, front, out = np.eye(3), AHEAD, OUT
    # Seams, strips and rivets, for the paint.
    for y in (1.2, 0.0, -0.95):
        b.box((1.5, 0.10, 0.015), (0, y, 1.92 - 0.022 * (1.94 - y) / 2.9 + 0.022), fine, bevel=0.004)
        for d in (-0.035, 0.035):
            rivets(b, (-0.7, y + d, 1.94), (0.7, y + d, 1.94), 0.145, flat, 0.024)
    slope = turned(0, 17)
    for y, z in ((-1.7, 1.692), (-2.5, 1.448)):
        b.box((1.5, 0.10, 0.015), (0, y, z), fine, bevel=0.004, turn=slope)
        for d in (-0.035, 0.035):
            rivets(b, (-0.7, y + d, z + 0.01), (0.7, y + d, z + 0.01), 0.145, slope, 0.024)
    nose = turned(0, -33)
    b.box((1.5, 0.08, 0.015), (0, 3.02, 1.64), fine, bevel=0.004, turn=nose)
    rivets(b, (-0.7, 3.10, 1.60), (0.7, 3.10, 1.60), 0.145, nose)
    rivets(b, (-0.7, 2.86, 1.755), (0.7, 2.86, 1.755), 0.145, nose)
    for z in (1.80, 2.40):
        rivets(b, (-0.66, 2.80 - (z - 1.7) * 0.13, z), (0.66, 2.80 - (z - 1.7) * 0.13, z), 0.145, front)
    rivets(b, (-0.52, -3.82, 1.26), (0.52, -3.82, 1.26), 0.14)
    rivets(b, (-0.62, 2.10, 2.46), (0.62, 2.10, 2.46), 0.145, flat)
    rivets(b, (-0.62, 2.62, 2.46), (0.62, 2.62, 2.46), 0.145, flat)
    b.box((0.012, 0.7, 0.01), (0, 2.35, 2.465), fine, "dark", 0.002)
    d = Part()
    rivets(d, (0.52, -3.82, 1.26), (0.52, -3.40, 1.26), 0.14)
    for z in (1.82, 2.40):
        rivets(d, (0.735, 2.05, z), (0.72, 2.66, z), 0.145, out)
    rivets(d, (0.52, 2.10, 2.46), (0.52, 2.62, 2.46), 0.145, flat)
    rivets(d, (0.50, -3.87, 0.76), (0.50, -3.87, 1.22), 0.09, AHEAD @ np.diag([1, 1, -1]), 0.024)
    both(b, d)
    return b


def frame(fine):
    """The left track's frame: the tall side plate with its strips, doors and rivets, just inside the belt."""
    b, whole = Part(), fine == WHOLE
    line = inset(curve(RIM, 12 if whole else 3 if fine else 2), PLATE + 0.065)
    b.slab(line, 0.78, 1.245, crease=30)
    if not whole:
        return b
    edge = inset(curve(RIM, 12), 0.22)
    run = np.r_[0, np.cumsum(np.hypot(*np.diff(np.r_[edge, edge[:1]], axis=0).T))]
    for by, step in ((0.17, 0.15), (0.29, 0.15)):
        ring = inset(curve(RIM, 12), by)
        for s in np.arange(0, run[-1], step):
            y, z = (np.interp(s, run, np.r_[ring[:, k], ring[:1, k]]) for k in (0, 1))
            b.round([(0.030, 0), (0.024, 0.016), (0, 0.024)], 7, (1.245, y, z), OUT, "steel")
    # Vertical strips over the plates' joints, and one along the foot.
    for y, z0, z1 in ((2.75, 0.62, 1.86), (1.78, 0.30, 1.98), (-0.75, 0.25, 2.00), (-1.75, 0.25, 1.72), (-2.75, 0.40, 1.34)):
        b.box((0.022, 0.12, z1 - z0), (1.25, y, (z0 + z1) / 2), fine, bevel=0.006)
        for d in (-0.035, 0.035):
            rivets(b, (1.258, y + d, z0 + 0.06), (1.258, y + d, z1 - 0.06), 0.14, OUT, 0.026)
    b.box((0.022, 4.4, 0.10), (1.25, 0.0, 0.46), fine, bevel=0.006)
    rivets(b, (1.258, -2.1, 0.46), (1.258, 2.1, 0.46), 0.14, OUT, 0.026)
    # An access plate toward the tail, the mud chutes, the bosses of the tensioner and the drive.
    b.box((0.03, 0.46, 0.46), (1.255, -2.25, 0.92), fine, bevel=0.008)
    for y in (-2.43, -2.07):
        rivets(b, (1.268, y, 0.74), (1.268, y, 1.10), 0.09, OUT, 0.024)
    for y in (2.30, -1.25):
        b.box((0.02, 0.50, 0.16), (1.25, y, 1.55 if y > 0 else 1.45), fine, "dark", 0.006)
    for y, z, r in ((3.38, 1.42, 0.17), (-3.42, 0.62, 0.20)):
        b.round([(r, 0), (r, 0.03), (r * 0.6, 0.045), (r * 0.5, 0.02), (0, 0.03)], 20, (1.24, y, z), OUT)
        for k in range(8):
            a = k * math.tau / 8
            b.round([(0.02, 0), (0, 0.018)], 7, (1.27, y + r * 0.8 * math.cos(a), z + r * 0.8 * math.sin(a)), OUT, "steel")
    return b


def sponson(fine):
    """The left sponson: a deep box whose front corner holds the gun's round shield, its foot cut away below, its tail drawn in."""
    b, whole = Part(), fine == WHOLE
    plan = [(1.20, -0.58), (1.62, -0.55), (2.03, 0.30), (2.03, 1.02), (1.90, 1.28), (1.20, 1.60)]
    foot = [(1.20, -0.45), (1.42, -0.42), (1.58, 0.30), (1.58, 0.94), (1.52, 1.12), (1.20, 1.36)]
    b.loft([np.column_stack([np.array(o), np.full(6, z)]) for o, z in ((foot, 0.56), (plan, 0.98), (plan, 1.94))], crease=20, wrap=True, ends=(True, True))
    # The shield the gun turns in, a drum set into the front corner.
    n = 28 if whole else 12 if fine else 7
    b.round([(0.36, 1.18), (0.36, 1.86), (0.34, 1.88), (0, 1.88)] if fine else [(0.36, 1.18), (0.36, 1.88)], n, (GUN_X - 0.02, GUN_Y - 0.12, 0), crease=40)
    if not whole:
        return b
    rivets(b, (1.30, -0.50, 1.94), (1.96, 0.30, 1.94), 0.11)
    rivets(b, (1.97, 0.32, 1.94), (1.97, 1.0, 1.94), 0.11)
    for y in (-0.5, 0.35, 1.0):
        rivets(b, (1.26, y, 1.94), (1.60, y, 1.94), 0.11)
    for z in (1.06, 1.86):
        rivets(b, (2.03, 0.34, z), (2.03, 0.98, z), 0.14, OUT)
        slant = turned(2, -25.7) @ OUT
        rivets(b, (1.65, -0.49, z), (2.01, 0.26, z), 0.14, slant)
    b.box((0.02, 0.035, 0.86), (2.03, 0.33, 1.46), fine, "dark", 0.004)
    b.box((0.03, 0.28, 0.07), (2.035, 0.66, 1.62), fine, "dark", 0.006)
    b.box((0.03, 0.40, 0.16), (2.03, 0.66, 1.62), fine, bevel=0.008)
    turn = turned(2, -25.7)
    b.box((0.03, 0.44, 0.74), (1.84, -0.09, 1.44), fine, bevel=0.01, turn=turn)
    b.box((0.05, 0.10, 0.05), (1.87, 0.03, 1.44), fine, "steel", 0.01, turn)
    b.box((0.05, 0.06, 0.12), (1.79, -0.26, 1.70), fine, "steel", 0.01, turn)
    b.box((0.05, 0.06, 0.12), (1.79, -0.26, 1.16), fine, "steel", 0.01, turn)
    return b


BORE = [(0.130, 0.16), (0.130, 0.30), (0.100, 0.32), (0.096, 0.62), (0.082, 0.66), (0.076, 1.10), (0.090, 1.12), (0.090, 1.17), (0.066, 1.18)]


def shield(fine):
    b = Part()
    b.box((0.30, 0.10, 0.36), (GUN_X, GUN_Y + 0.225, FIRE), fine, bevel=0.02)
    if fine == WHOLE:
        for x in (-0.145, 0.11):
            for z in (-0.14, 0.14):
                b.round([(0.022, 0), (0, 0.018)], 7, (GUN_X + x, GUN_Y + 0.275, FIRE + z), AHEAD, "steel")
    return b


def gun(fine):
    """The left six-pounder, short as it was cut down for tanks."""
    b, whole = Part(), fine == WHOLE
    n = 24 if whole else 11 if fine else 6
    at = (GUN_X, GUN_Y, FIRE)
    b.round(BORE if fine else [BORE[k] for k in (0, 1, 3, 5, 8)], n, at, AHEAD, "tube", 35)
    b.round([(0.066, 1.18), (0.045, 1.16), (0, 1.14)][::1 if fine else 2], n, at, AHEAD, "dark", chart="black")
    return b


def hatch(fine):
    """The lid in the cab's roof."""
    b = Part()
    b.box((0.60, 0.44, 0.04), (0, 2.36, 2.475), fine, bevel=0.01, chart="top")
    if fine == WHOLE:
        b.box((0.16, 0.03, 0.03), (0, 2.50, 2.50), fine, "steel", 0.006)
        for x in (-0.2, 0.2):
            b.box((0.08, 0.08, 0.03), (x, 2.16, 2.495), fine, "steel", 0.006)
    return b


# ---------------------------------------------------------------- colour

LOOK = {"paint": np.array([150, 129, 91.]), "sun": np.array([184, 164, 122.]), "deep": np.array([50, 42, 29.]), "steel": np.array([66, 55, 47.]),
        "gun": np.array([72, 66, 58.]), "mud": np.array([112, 86, 60.]), "worn": np.array([158, 142, 122.]), "bleach": 0.5, "wear": 0.75, "mud high": 8.5}
TONES = {"iron": ("steel", (40, 40), (78, 70, 60), 0.9), "rust": ("steel", (56, 44), (106, 72, 52), 0.95), "black": ("dark", (20, 20), (28, 24, 20), 1),
         "wood": ("wood", (56, 40), (112, 94, 66), 0.8), "inner": ("dark", (32, 32), (40, 34, 28), 0.9)}


def colours(p):
    """Service brown, with olive where it has not weathered."""
    return mix(np.broadcast_to(LOOK["paint"], p.shape).copy(), [116, 112, 74], np.clip(noise3(p, 5.0, 41) * 1.8 - 0.75, 0, 1) * 0.35)


def charts():
    return {
        "hull": T.flats("", (-0.82, -4.06, 0.40), (0.82, 3.46, 2.53), (6, 14, 17, 15)),
        "frame": T.flats("f", (0.74, -4.0, 0.04), (1.29, 4.0, 2.2), (15, 3, 5, 5)),
        "sponson": T.flats("s", (1.18, -0.60, 0.54), (2.06, 1.62, 1.96), (18, 17, 18, 13)),
        "gun": T.flats("g", (1.54, 1.40, 1.34), (1.87, 2.48, 1.74), (15, 15, 16, 3)),
        "plain": T.patches(TONES),
        "belt": T.tread(LOOK, ((0.17, 0.05, 0.95), (0.62, 0.05, 0.3)), lambda v: np.clip(1.4 - np.abs(np.abs(v - 0.5) - 0.40) * 30, 0, 1)),
    }


PARTS = {"hull": (hull, HULL, False), "frame": (frame, HULL, True), "sponson": (sponson, HULL, True),
         "shield": (shield, HULL, True), "gun": (gun, GUN, True), "hatch": (hatch, HATCH, False)}
SHARES = {"hatch": "hull", "shield": "gun"}
SHADED = {}
BAR = ((0.02, 0.055), (0.12, 0.105), (0.34, 0.066))


def rig():
    middle, hinge = np.array([0, -0.4, 0.3]) * M, np.array([0, 2.14, 2.47]) * M
    seat = np.array([0, GUN_Y, FIRE]) * M

    def shot(t):
        # No springs or turret. Both six-pounders elevate together, and the
        # whole tank rocks on the rear edge of its footprint, then the front.
        aim, back, spring = T.tank.firing(t)
        edge = np.array([0, RIM[-1 if spring > 0 else 1][0], 0]) * M
        body = T.tilt(2.1 * spring, at=edge, move=(0, -0.145 * M * spring, 0))
        return body, T.STILL, T.tilt(12 * aim, at=seat, move=(0, -0.30 * M * back, 0)), T.STILL

    def loss(t):
        # The blast rolls the rigid frame onto the left track and sponson.
        # Pivot around the outer edge so the belt never cuts through the stone.
        up = math.sin(min(t / 0.48, 1) * math.pi)
        fall = T.ease((t - 0.05) / 0.55)
        edge = np.array([TRACK[1], 0, 0]) * M
        contact = math.degrees(math.atan2(0.98, 2.03 - TRACK[1]))  # outside corner of the sponson
        body = T.tilt(0, -contact * fall - 4 * up, edge, (-0.62 * M * fall, 0, 1.5 * up))
        return body, T.STILL, T.tilt(-14 * fall, at=seat), T.tilt(118 * T.ease(t / 0.3), at=hinge)
    return {"sprung": False, "drive": 0.7, "middle": middle, "shot": shot, "loss": loss}


def sizes(own, line):
    """What `landship-parts.json` lists, read off the shapes in metres."""
    def reach(name, axis):
        p = own[name].get("p").reshape(-1, 3) / M
        return p[:, axis].min(), p[:, axis].max()
    rim = curve(RIM)
    top, nose = rim[rim[:, 1].argmax()], rim[rim[:, 0].argmax()]
    return {"length": np.ptp(rim[:, 0]), "width over sponsons": 2 * reach("sponson", 0)[1], "width without them": 2 * TRACK[1], "height": reach("hatch", 2)[1],
            "track height": top[1], "foremost point above ground": nose[1], "track width": TRACK[1] - TRACK[0], "plate pitch": line.long / M / LINKS,
            "gun above ground": FIRE, "sponson length": np.ptp(reach("sponson", 1)), "cab length": CAB[1] - CAB[0], "barrel beyond its shield": BORE[-1][1] - 0.24}


if __name__ == "__main__":
    T.command(__doc__, sys.modules[__name__])
