"""What the 3D map's older tanks share: parts given in metres, tracks that run, their movement, their paint and their measuring.

It stands on `bake.py`, which draws a detailed twin of the vehicle into flat pictures. A builder here gives every part in metres as
published for one real type, x to the vehicle's left, y ahead, z up from the ground, and one scale turns metres into map units.

Bones: 0 stone, 1 hull, 2 turret, 3 gun, 4 hatch, then what rolls: road wheels, idler, drive wheel, and the pieces of the belt. Both
tracks share their bones, for they lie at the same places seen from the side.
"""
import argparse
import json
import math
from pathlib import Path

import numpy as np

import bake
from bake import CORNER, FAR, FINE, GLOSS, HOLD, MATS, NEAR, OUT, ROOT, STONE, WHOLE, Body, Flat, Patch, mix, noise3, tank  # noqa: F401

HULL, TURRET, GUN, HATCH, ROLLS = 1, 2, 3, 4, 5


class Part(Body):
    """A body whose shapes are given in metres."""
    metre = 1.0

    def solid(self, s, mat="paint", at=(0, 0, 0), turn=np.eye(3), chart=""):
        for p, n in zip(s.p, s.n):
            self.put((p @ np.asarray(turn).T + at) * self.metre, n @ np.asarray(turn).T, mat, chart)

    def box(self, size, at, fine, mat="paint", bevel=0.012, turn=np.eye(3), taper=(1, 1), chart=""):
        super().box(size, at, fine, mat, bevel, turn, taper, chart)

    def slab(self, outline, x0, x1, mat="paint", crease=30, chart="", caps=True):
        """An outline in (y, z), run from x0 to x1."""
        o = np.asarray(outline, float)
        o = o if np.sum(o[:, 0] * np.roll(o[:, 1], -1) - np.roll(o[:, 0], -1) * o[:, 1]) > 0 else o[::-1]
        a, b = (np.column_stack([np.full(len(o), x), o]) for x in sorted((x0, x1)))
        self.loft([a, b], mat, crease, True, chart)
        if caps:
            f = np.array(bake.ears(o))
            self.mesh(b, f, mat, crease, chart)
            self.mesh(a, f[:, ::-1], mat, crease, chart)

    def hollow(self, rows, thick, mat="paint", chart="", inside="inner"):
        """A bent sheet of metal: `rows` run along it, each a foot and a head. Both faces, and the edge along the top and the ends."""
        rows = np.asarray(rows, float)
        way = np.gradient(rows[:, 0, :2], axis=0)
        way /= np.linalg.norm(way, axis=1, keepdims=True)
        out = np.column_stack([way[:, 1], -way[:, 0], np.zeros(len(way))])[:, None]
        back = rows - out * thick
        self.loft(rows[:, ::-1], mat, 35, chart=chart)
        self.loft(back, mat, 35, chart=inside)
        self.loft(np.stack([back[:, 1], rows[:, 1]], 1), mat, 35, chart=chart)
        self.loft(np.stack([rows[:, 0], back[:, 0]], 1), mat, 35, chart=chart)
        for k, flip in ((0, 1), (-1, -1)):
            self.loft([[rows[k, 0], rows[k, 1]][::flip], [back[k, 0], back[k, 1]][::flip]], mat, 35, chart=chart)


def prism(foot, head, z0, z1):
    """Rows for `loft`: one outline, given anticlockwise from above, up to another. Heights may differ from corner to corner."""
    return [np.column_stack([np.asarray(o, float), np.broadcast_to(z, len(o))]) for o, z in ((foot, z0), (head, z1))]


def both(b, side):
    b.take(side)
    b.take(side, mirror=True)


def rod(b, a, c, r, sides, mat="steel", chart=""):
    """A round bar between two places."""
    a, c = np.asarray(a, float), np.asarray(c, float)
    long = np.linalg.norm(c - a)
    z = (c - a) / long
    x = np.cross(z, [0.31, 0.2, 0.93])
    x /= np.linalg.norm(x)
    b.round([(r, 0), (r, long)], sides, a, np.stack([x, np.cross(z, x), z], 1), mat, chart=chart)


# ---------------------------------------------------------------- the belt

class Belt:
    """One track: `links` alike, `per` of them to a bone. `line` is its closed inner side in metres, from the middle of its foot
    toward the nose and round."""

    def __init__(self, line, links, per, x, thick, metre):
        line = np.asarray(line, float) * metre
        line = np.concatenate([line, line[:1]])
        run = np.r_[0, np.cumsum(np.hypot(*np.diff(line, axis=0).T))]
        self.line, self.run, self.long = line, run, run[-1]
        self.links, self.per, self.count = links, per, links // per
        assert self.count * per == links
        self.x, self.thick, self.first = np.asarray(x) * metre, thick * metre, None

    def at(self, s):
        return np.stack([np.interp(s, self.run, self.line[:, k], period=self.long) for k in (0, 1)], -1)

    def frames(self, moved):
        """For each bone, when the belt has run on by `moved`: its middle and the way it points."""
        s = np.arange(self.count) * self.long / self.count
        a, b = self.at(s + moved), self.at(s + self.long / self.count + moved)
        way = (b - a) / np.linalg.norm(b - a, axis=1, keepdims=True)
        return (a + b) / 2, way

    def moves(self, moved):
        """Each bone's 3 x 4 matrix on the board."""
        (p, a), (q, b) = self.frames(0), self.frames(moved)
        c, s = (a * b).sum(1), a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]
        m = np.zeros((self.count, 3, 4))
        m[:, 0, 0] = 1
        m[:, 1, 1], m[:, 1, 2], m[:, 2, 1], m[:, 2, 2] = c, -s, s, c
        p, q = p + [0, STONE], q + [0, STONE]
        m[:, 1:, 3] = q - np.einsum("nij,nj->ni", m[:, 1:, 1:3], p)
        return m

    def hold(self, link):
        """The two bones a place hangs on, counted in links along the belt, and the first one's share."""
        k = link / self.per - 0.5
        a = np.floor(k)
        return a.astype(int) % self.count, (a.astype(int) + 1) % self.count, 1 - (k - a)

    def spot(self, link, high):
        """Where a place on the belt must stand at rest so that, carried by its bones, it keeps to the line all the way round."""
        a, b, share = self.hold(np.array([link]))
        left, right = np.zeros((2, 2)), np.zeros(2)
        for step in range(-24, 24):
            moved = step / 48 * self.long if step else 0
            heavy = 6.0 if step == 0 else 1.0
            m = self.moves(moved)
            k = share[0] * m[a[0], 1:] + (1 - share[0]) * m[b[0], 1:]
            s = link * self.long / self.links + moved
            p, q = self.at(s - 0.05), self.at(s + 0.05)
            way = (q - p) / np.linalg.norm(q - p)
            goal = self.at(s) + high * np.array([way[1], -way[0]]) + [0, STONE]
            left += heavy * k[:, 1:3].T @ k[:, 1:3]
            right += heavy * k[:, 1:3].T @ (goal - k[:, 3])
        return np.linalg.solve(left, right) - [0, STONE]


def belted(belt, fine, bar, chart="tread", side="link"):
    """The belt's left track. `bar` lists (how far along a link, how high) over its outer side. Faces name their bone and the share
    each corner has in it: `level` reads both."""
    body, holds = Part(), []
    x0, x1 = belt.x
    marks = [(u, h * Part.metre) for u, h in (bar if fine else [(0, belt.thick / Part.metre)])]
    steps = [(k + u, h) for k in range(0, belt.links, 1 if fine else belt.per) for u, h in marks]
    steps.append((belt.links, steps[0][1]))
    top = np.array([belt.spot(s, h) for s, h in steps])
    foot = np.array([belt.spot(k * belt.per, 0.0) for k in range(belt.count + 1)])
    ways = []
    for i in range(len(steps) - 1):
        a, b = top[i], top[i + 1]
        ways.append(np.array([(b - a)[1], -(b - a)[0]]) / np.linalg.norm(b - a))

    def face(p, n, links, name, uv):
        for t in ((0, 1, 2), (0, 2, 3)):
            q, m = np.array([p[k] for k in t]), np.array([n[k] for k in t])
            own = [t[0], t[1], t[2]]
            if np.cross(q[1] - q[0], q[2] - q[0]) @ m.sum(0) < 0:
                q, m, own = q[::-1], m[::-1], own[::-1]
            holds.append([links[k] for k in own])
            body.put(q[None], m[None], "steel", name, uv=np.array([[uv[k] for k in own]], float), ring=-1)

    # One soft direction at each joint, so that neighbours share their corners.
    soft = np.array([ways[i - 1] + ways[i % len(ways)] for i in range(len(steps))])
    soft /= np.linalg.norm(soft, axis=1, keepdims=True)
    h = SHOES[0][1]
    for i in range(len(ways)):
        (s0, _), (s1, _) = steps[i], steps[i + 1]
        a, b, m, m1 = top[i], top[i + 1], [0, *soft[i]], [0, *soft[i + 1]]
        u0 = (LEAD + s0 % ROUND) * LINK
        u1 = u0 + (s1 - s0) * LINK
        face([[x0, *a], [x1, *a], [x1, *b], [x0, *b]], [m, m, m1, m1], [s0, s0, s1, s1], chart, [(u0, 1), (u0, h - 1), (u1, h - 1), (u1, 1)])
    h = SHOES[1][1]
    for k in range(belt.count):
        s0, s1 = k * belt.per, (k + 1) * belt.per
        a, b = foot[k], foot[k + 1]
        n = np.array([(b - a)[1], -(b - a)[0]]) / np.linalg.norm(b - a)
        if fine:
            face([[x0, *a], [x1, *a], [x1, *b], [x0, *b]], [[0, *-n]] * 4, [s0, s0, s1, s1], "inner", [(3, 3), (3, 20), (20, 20), (20, 3)])
        own = [i for i in range(len(steps)) if s0 <= steps[i][0] <= s1]
        for x, out in ((x1, 1), (x0, -1)) if fine else ((x1, 1),):
            u0 = (LEAD + s0 % ROUND) * LINK
            # A strip from the belt's inner edge to its toothed outer one.
            for i, j in zip(own, own[1:]) if out > 0 else [(own[0], own[-1])]:
                sa, sb = steps[i][0], steps[j][0]
                fa, fb = (sa - s0) / belt.per, (sb - s0) / belt.per
                face([[x, *(a + (b - a) * fa)], [x, *top[i]], [x, *top[j]], [x, *(a + (b - a) * fb)]], [[out, 0, 0]] * 4,
                     [sa, sa, sb, sb], side, [(u0 + (sa - s0) * LINK, 1), (u0 + (sa - s0) * LINK, h - 1),
                                              (u0 + (sb - s0) * LINK, h - 1), (u0 + (sb - s0) * LINK, 1)])
    body.holds = np.array(holds, float)
    return body


# The pictures of the tread and of the belt's edge: pixels to a link, and after how many links they repeat, which pieces of two and of
# three links both divide. They begin a little before the first link and end after the last, for a face that reaches over the joint.
LINK, ROUND, LEAD = 22, 12, 0.4
SHOES = [((ROUND + 1) * LINK, 44), ((ROUND + 1) * LINK, 12)]


class Strip:
    """A picture whose places the faces bring along."""
    auto = False

    def __init__(self, name, size, paint):
        self.name, self.size, self.paint = name, size, paint


# ---------------------------------------------------------------- wheels and movement

def turn_x(angle, y, z):
    """A wheel that has rolled ahead by `angle` about its axle, on the board."""
    c, s = math.cos(angle), math.sin(angle)
    m = np.array([[1, 0, 0], [0, c, s], [0, -s, c]])
    at = np.array([0, y, z + STONE])
    return np.column_stack([m, at - m @ at])


def tilt(pitch=0.0, roll=0.0, at=(0, 0, 0), move=(0, 0, 0)):
    """Nose up by `pitch` degrees, left side up by `roll`, about a place in map units over the stone, then moved."""
    m = bake.turned(1, -roll) @ bake.turned(0, pitch)
    at = np.asarray(at, float) + [0, 0, STONE]
    return np.column_stack([m, at - m @ at + move])


def then(a, b):
    """`b` first, then `a`."""
    return np.column_stack([a[:, :3] @ b[:, :3], a[:, :3] @ b[:, 3] + a[:, 3]])


STILL = np.eye(3, 4)
DRIVE, SHOT, LOSS = 64, 32, 15  # rows


def fire(t, middle, seat, stroke, pitch, travel, ring):
    """The turret trains as a whole. Only the tube recoils inside the shield."""
    aim, back, spring = tank.firing(t)
    hull = tilt(pitch * spring, at=middle, move=(0, -travel * spring, 0))
    centre = ring + [0, 0, STONE]
    turn = bake.turned(2, -15 * aim)
    turret = np.column_stack([turn, centre - turn @ centre])
    gun = tilt(4 * aim, at=seat, move=(0, -stroke * back, 0))
    return hull, turret, gun, STILL


def wreck(t, middle, ring, seat, hinge, scale, side):
    """The turret flies off its ring and catches on the hull edge. The open lid follows it."""
    jump = math.sin(min(t / 0.43, 1) * math.pi)
    drop = ease((t - 0.06) / 0.38)
    # The rim bites into the deck on landing. A smaller bounce takes the
    # last of the motion out of the turret before it wedges in the ring.
    bounce = math.sin(math.pi * min(max((t - 0.43) / 0.21, 0), 1))
    body = tilt(1.5 * jump - 1.8 * drop, -side * 4 * drop, middle, (0, 0, 0.5 * jump))
    centre = ring + [0, 0, STONE]
    turn = bake.turned(2, -side * 52 * drop)
    spin = np.column_stack([turn, centre - turn @ centre])
    shift = np.array([side * 0.32 * drop, -0.07 * drop, 0.53 * jump + 0.085 * bounce - 0.11 * drop]) * scale
    # Both land on the same edge. The Panzer turns the other way so its gun clears the raised skirt.
    crown = then(tilt(3 * jump, -11 * drop - 4 * bounce, ring, shift), spin)
    return body, crown, tilt(-13 * drop, at=seat), tilt(112 * ease(t / 0.3), at=hinge)


def movement(belt, wheels, rig):
    """Every row of the pack, and its clips. `wheels` lists (y, z, radius) in map units in the order of their bones."""
    def row(rolled, hull=STILL, turret=STILL, gun=STILL, hatch=STILL):
        rolls = [turn_x(math.tau * round(belt.long / (math.tau * r)) * rolled, y, z) for y, z, r in wheels]
        crown = then(hull, turret)
        # On springs the hull rocks and the tracks lie still. Without them all of it moves as one.
        links = belt.moves(-rolled * belt.long)
        links = links if rig["sprung"] else [then(hull, m) for m in links]
        return np.array([STILL, hull, crown, then(crown, gun), then(crown, hatch), *rolls, *links])

    rows = [row(0)]
    for k in range(DRIVE):
        t = k / DRIVE
        rock = tilt(rig["drive"] * math.sin(math.tau * 2 * t), 0.3 * rig["drive"] * math.sin(math.tau * 3 * t + 0.6), rig["middle"],
                    (0, 0, 0.09 * math.sin(math.tau * 4 * t)))
        rows.append(row(t, then(rock, tilt(0, -0.3 * rig["drive"] * math.sin(0.6), rig["middle"]))))
    for k in range(SHOT):
        t = k / (SHOT - 1)
        rows.append(row(0, *rig["shot"](t)))
    for k in range(LOSS):
        rows.append(row(0, *rig["loss"](k / (LOSS - 1))))
    clips = {"march": {"count": DRIVE, "first": 1, "loop": True, "seconds": 1.6, "stride": round(belt.long, 3)},
             "strike": {"count": SHOT, "first": 1 + DRIVE, "hit": 0.35, "seconds": 1.0},
             "fall": {"count": LOSS, "first": 1 + DRIVE + SHOT, "seconds": 0.7}}
    return np.array(rows), clips


def ease(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------- colour

def finish(look, mat, p, n, proud, free, low, paint=None):
    """The colour of each place: its material, then shade, wear and dirt. `low` is its height over the ground in map units; `paint`
    gives the vehicle's own colours by place."""
    is_ = {m: mat == k for k, m in enumerate(MATS)}
    c = np.broadcast_to(look["paint"], (*mat.shape, 3)).astype(float).copy() if paint is None else paint(p)
    c = mix(c, look["sun"], (noise3(p, 3.6, 1) - 0.52) * 0.55)
    c = mix(c, look["deep"], (0.44 - noise3(p, 2.4, 2)) * 0.6)
    plain = is_["paint"] | is_["hub"]
    for name, tone in (("steel", look["steel"]), ("dark", [32, 28, 23]), ("rubber", [50, 48, 46]), ("wood", [134, 98, 60]),
                       ("cloth", [126, 112, 82]), ("lamp", [212, 206, 184]), ("tube", look["gun"])):
        c[is_[name]] = tone
    c = np.where(is_["tube"][..., None] & (paint is not None), paint(p) if paint else c, c)
    glass = mix(np.tile(np.array([44, 52, 54.]), (*mat.shape, 1)), [132, 140, 134], 0.1 + 0.5 * noise3(p, 0.9, 5))
    c = np.where(is_["glass"][..., None], glass, c)
    solid = ~is_["glass"] & ~is_["lamp"]
    plain = plain | is_["tube"]
    # What looks up is bleached and dusty.
    c = np.where((plain & (n[..., 2] > 0))[..., None], mix(c, look["sun"], np.clip(n[..., 2] - 0.35, 0, 0.65) * look["bleach"]), c)
    c = c * np.where(solid, 1 + 0.14 * np.clip(n[..., 2], -1, 0.3), 1)[..., None]
    c = c * (0.36 + 0.64 * np.clip(free, 0, 1) ** 0.8)[..., None]
    c = c * np.where(solid, 0.94 + 0.12 * noise3(p, 0.45, 3), 1)[..., None]
    # Edges worn bright, dirt in the corners, rain runs down the sides, rust where the paint has gone.
    edge = np.clip((proud - 0.03) / 0.11, 0, 1) * (0.5 + 0.5 * noise3(p, 0.8, 6))
    c = np.where((plain | is_["steel"] | is_["wood"])[..., None], mix(c, np.asarray(look["sun"]) * 1.1, edge * look["wear"]), c)
    c = np.where(is_["rubber"][..., None], mix(c, [128, 118, 100], np.clip((proud - 0.03) / 0.1, 0, 1) * 0.4), c)
    c = np.where(solid[..., None], mix(c, np.asarray(look["deep"]) * 0.55, np.clip((-proud - 0.025) / 0.13, 0, 1) * 0.72), c)
    run = noise3(p * [1, 1, 0.12], 0.55, 11) * noise3(p, 3.0, 12)
    c = np.where((plain & (np.abs(n[..., 2]) < 0.6))[..., None], mix(c, look["deep"], np.clip(run - 0.36, 0, 1) * 1.5), c)
    chip = np.clip(noise3(p, 0.4, 7) * noise3(p, 2.6, 8) - 0.55, 0, 1) * 2.6
    c = np.where(plain[..., None], mix(c, [116, 70, 42], chip), c)
    mud = np.clip((look["mud high"] - low) / look["mud high"], 0, 1) * (0.15 + 0.75 * noise3(p, 1.5, 9) * (0.6 + 0.8 * noise3(p, 0.5, 10)))
    return np.where(solid[..., None], mix(c, look["mud"], mud), c)


def tread(look, bars, across):
    """The tread and the edge of the belt, a run of links that differ, so that the eye can follow them. `across(v)` gives the lines
    that run along the belt, for a place from 0 to 1 over its width."""
    def broad():
        w, h = SHOES[0]
        y, x = (np.mgrid[:h * FINE, :w * FINE] + 0.5) / FINE
        u, v = (x / LINK - LEAD) % ROUND, y / h
        own, k = np.floor(u).astype(int), u % 1
        p = np.stack([u * 1.7, v * 6, 0 * u], -1)
        c = np.tile(np.asarray(look["steel"], float), (*u.shape, 1))
        c = mix(c, look["mud"], 0.1 + 0.6 * noise3(p, 1.1, 21))
        # Clods stay in some links and not in others.
        clod = np.array([0.0, 0.1, 0.75, 0.2, 0.0, 0.9, 0.55, 0.0, 0.15, 0.6, 0.05, 0.35])[own]
        c = mix(c, np.asarray(look["mud"]) * 1.15, clod * (0.35 + 0.8 * noise3(p, 0.7, 22)))
        for at, half, light in bars:
            lit = np.clip((half - np.abs(k - at)) / 0.05, 0, 1)
            c = mix(c, look["worn"], lit * light * (0.6 + 0.5 * noise3(p, 0.8, 23)))
        c = mix(c, [22, 19, 16], np.clip((np.abs(k - 0.5) - 0.415) / 0.06, 0, 1) * 0.92)
        c = mix(c, [26, 22, 18], across(v) * 0.75)
        return c * (0.9 + 0.2 * noise3(p, 0.35, 24))[..., None], np.ones(u.shape, bool)

    def edge():
        w, h = SHOES[1]
        y, x = (np.mgrid[:h * FINE, :w * FINE] + 0.5) / FINE
        u, v = (x / LINK - LEAD) % ROUND, y / h
        p = np.stack([u * 1.7, v * 1.5, 0 * u + 7], -1)
        c = mix(np.tile(np.asarray(look["steel"], float) * 0.85, (*u.shape, 1)), look["mud"], 0.15 + 0.6 * noise3(p, 0.8, 25))
        c = mix(c, [20, 17, 14], np.clip((np.abs(u % 1 - 0.5) - 0.38) / 0.06, 0, 1) * 0.9)
        pin = np.hypot((u % 1 - 0.5) * 22, (v - 0.4) * h)
        return mix(c, look["worn"], np.clip(2.2 - pin, 0, 1) * 0.5), np.ones(u.shape, bool)
    return [Strip("tread", SHOES[0], broad), Strip("link", SHOES[1], edge)]


# ---------------------------------------------------------------- the pack

def level(k, body, belt, belt_body, charts, size, trim):
    """One copy, as `bake.level`, with a belt whose corners hang on two bones."""
    at, room = ({c.name: getattr(c, k) for c in charts} for k in ("at", "size"))

    def rows(b):
        return [b.get(q) for q in ("p", "n", "uv", "bone", "mat", "ring", "chart")]
    p, n, uv, bone, mat, ring, chart = rows(body)
    if trim:
        keep = ~bake.hidden(np.concatenate([p, belt_body.get("p"), belt_body.get("p") * [-1, 1, 1]]) + [0, 0, STONE])[:len(p)] | (ring != 0)
        # A dislodged turret uncovers the deck that was hidden at rest.
        if np.any(bone == TURRET):
            keep |= (bone == HULL) & (n[:, :, 2].mean(1) > 0.6) & (np.linalg.norm(p.mean(1)[:, :2], axis=1) < 1.4 * Part.metre)
        p, n, uv, bone, mat, ring, chart = (a[keep] for a in (p, n, uv, bone, mat, ring, chart))
    two, share = np.repeat(bone[:, None], 3, 1), np.ones((len(p), 3))
    b = rows(belt_body)
    link = belt_body.holds
    one, other, part = belt.hold(link)
    bones = np.repeat(bone[:, None], 3, 1)
    for mirror in (False, True):
        q = [b[0], b[1], b[2]]
        o, r, s = one + belt.first, other + belt.first, part
        if mirror:
            q = [(q[0] * [-1, 1, 1])[:, ::-1], (q[1] * [-1, 1, 1])[:, ::-1], q[2][:, ::-1]]
            o, r, s = o[:, ::-1], r[:, ::-1], s[:, ::-1]
        p, n, uv = (np.concatenate(v) for v in ((p, q[0]), (n, q[1]), (uv, q[2])))
        bones, two, share = (np.concatenate(v) for v in ((bones, o), (two, r), (share, s)))
        mat, ring, chart = (np.concatenate(v) for v in ((mat, b[4]), (ring, b[5]), (chart, b[6])))
    over = np.maximum(-uv, uv - np.array([room[c] for c in chart])[:, None]).max((1, 2))
    assert over.max() <= 0, f"faces reach out of their pictures: {sorted(set(chart[over > 0]))}, by {over.max():.1f} pixels"
    uv = uv + np.array([at[c] for c in chart])[:, None]
    p = p + [0, 0, STONE]
    base, order = tank.stone(k)
    ground = base["p"][order[:, ::-1]].astype(float)
    solid = np.concatenate([p, ground])
    shade = tank.openness(solid, p.reshape(-1, 3), n.reshape(-1, 3))
    under = tank.openness(solid, base["p"].astype(float), base["n"][:, :3] / 127.0)
    turns = np.repeat(ring, 3)
    # What rolls takes one shade all the way round.
    for g in np.unique(turns[turns > 0]):
        w = np.flatnonzero(turns == g)
        q = p.reshape(-1, 3)[w]
        mid = (q[:, 1:].min(0) + q[:, 1:].max(0)) / 2
        _, same = np.unique(np.round(np.column_stack([q[:, 0], np.hypot(*(q[:, 1:] - mid).T)]) * 3), axis=0, return_inverse=True)
        same = same.reshape(-1)
        shade[w] = (np.bincount(same, shade[w]) / np.bincount(same))[same] * 0.6 + 0.4 * 0.75
    shade[turns < 0] = np.repeat(np.array([dict(tread=0.8, link=0.72).get(c, 0.35) for c in chart[ring < 0]]), 3)
    base["n"][:, 3] = np.round(np.clip(under, 0, 1) * 127)
    base["uv"] = np.round((base["uv"] / 65535 * tank.SHEET + [size[0] - 768, 0]) / size * 65535)
    c = np.zeros(len(p) * 3, CORNER)
    c["p"] = np.round(p.reshape(-1, 3), 3)
    c["n"][:, :3] = np.round(n.reshape(-1, 3) * 31) * 4
    c["n"][:, 3] = np.round(np.clip(shade, 0.3, 1) * 21) * 6
    c["uv"] = np.round(np.round(uv.reshape(-1, 2) * 4) / 4 / size * 65535)
    c["x"][:, 1] = np.repeat(np.array([GLOSS.get(m, 45) for m in MATS])[mat], 3)
    hold = np.zeros(len(c), HOLD)
    part = np.round(share.reshape(-1) * 255).astype(int)
    hold["b"][:, 0], hold["s"][:, 0] = bones.reshape(-1), part
    hold["b"][:, 1], hold["s"][:, 1] = np.where(part < 255, two.reshape(-1), 0), 255 - part
    raw = np.concatenate([c.view("u1").reshape(-1, 24), hold.view("u1").reshape(-1, 8)], 1)
    _, first, back = np.unique(raw, axis=0, return_index=True, return_inverse=True)
    rank = np.argsort(np.argsort(first, kind="stable"), kind="stable")
    first = np.sort(first)
    tris = rank[back.reshape(-1)].reshape(-1, 3)[:, ::-1]
    tris = tris[(tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 0] != tris[:, 2])] + len(base)
    earth = np.zeros(len(base), HOLD)
    earth["s"][:, 0] = 255
    corners = np.concatenate([base, c[first]])
    assert len(corners) < 65536
    return corners, np.concatenate([order, tris]).astype("<u2"), np.concatenate([earth, hold[first]])


def measured(parts, found):
    """Hold the model against the real type: each listed size, in metres, within 5%."""
    wrong = []
    for name, row in parts["sizes"].items():
        off = found[name] / row["metres"] - 1
        print(f"  {name:32}{row['metres']:7.3f} m {found[name]:7.3f} m {off:+7.1%}")
        if abs(off) > 0.05:
            wrong.append(name)
    assert set(found) == set(parts["sizes"]), set(found) ^ set(parts["sizes"])
    assert not wrong, f"more than allowed from the real one: {wrong}"


def command(doc, v):
    ask = argparse.ArgumentParser(description=doc.split("\n")[0])
    ask.add_argument("--check", action="store_true", help="rebuild in memory and compare with the pack")
    ask.add_argument("--out", type=Path, default=ROOT / f"assets/tabletop/unit-{v.NAME}")
    ask = ask.parse_args()
    bake.write(build(v), ask.out, ask.check)


def flats(tag, low, high, scale):
    """Side, top, front and rear of a part between two corners, in metres. `scale` is in pixels to a map unit."""
    x, y, z = np.eye(3)
    (x0, y0, z0), (x1, y1, z1) = np.array(low) * Part.metre, np.array(high) * Part.metre
    s, t, f, r = scale
    return [Flat(tag + "side", y, -z, x, (y0, -z1), (y1, -z0), s, both=True), Flat(tag + "top", y, x, z, (y0, x0), (y1, x1), t),
            Flat(tag + "front", -x, -z, y, (-x1, -z1), (-x0, -z0), f), Flat(tag + "rear", x, -z, -y, (x0, -z1), (x1, -z0), r)]


def disc(name, r, scale):
    """The outer face of a wheel, a little more than `r` metres in radius."""
    r = r * 1.03 * Part.metre
    return [Flat(name, [0, 1, 0], [0, 0, -1], [1, 0, 0], (-r, -r), (r, r), scale, both=True)]


def patches(tones):
    """Plain pictures for small parts, from {name: (material, size, colour, how bright)}."""
    return [Patch(name, mat, size) for name, (mat, size, _, _) in tones.items()]


def vehicle(v, fine, sets):
    """One copy of the vehicle that module `v` describes, and its parts before they were put together."""
    whole, own = Part(), {}
    for name, (make, bone, pair) in v.PARTS.items():
        b = own[name] = make(fine)
        if not b.rows["p"]:
            continue
        if fine != WHOLE:
            b.lay(sets[v.SHARES.get(name, name)] + sets["plain"])
        whole.take(b, bone=bone)
        if pair:
            whole.take(b, bone=bone, mirror=True)
    for name, make in v.ROLLING.items():
        b = own[name] = make(fine)
        if fine != WHOLE:
            b.lay(sets[name] + sets["plain"])
    for k, (name, y, z, _) in enumerate(v.PLACES):
        w = Part()
        w.take(own[name], np.array([v.WHEEL_X, y, z]) * v.M, bone=ROLLS + k, ring=1 + k)
        both(whole, w)
    return whole, own


def build(v):
    """The files of the pack that module `v` describes."""
    sets, line = v.charts(), v.belt()
    line.first = ROLLS + len(v.PLACES)
    every = sum(sets.values(), [])
    print(f"sheet {bake.stack(every, v.SIZE, 256):.0%} full; belt {line.long:.2f}, {line.count} pieces")
    whole, own = vehicle(v, WHOLE, sets)
    measured(json.loads((Path(v.__file__).parent / f"{v.NAME}-parts.json").read_text()), v.sizes(own, line))
    solid = whole.get("p")

    def coat(mat, p, n, proud, free, uv):
        return finish(v.LOOK, mat, p, n, proud, free, p[..., 2], v.colours)

    def rolling(mat, p, n, proud, free, uv):
        return finish(v.LOOK, mat, p, n * [1, 0, 0], proud, free, np.full(mat.shape, 3.0))

    def plain(tone, bright):
        return lambda mat, p, n, proud, free, uv: finish({**v.LOOK, "steel": tone, "paint": tone}, mat, p, n * 0, proud, free,
                                                         np.full(mat.shape, 4.2)) * bright
    here, lying = (np.eye(3), np.zeros(3)), np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]], float)
    jobs = {}
    for name in v.PARTS:
        if name in v.SHARES:
            continue
        body = Part()
        for other in (name, *(k for k, to in v.SHARES.items() if to == name)):
            body.take(own[other])
        # Some parts keep off the shade of what hides them, or they would be black where a gap lets the eye in.
        shades = np.concatenate([own[k].get("p") for k in v.SHADED[name]]) if name in v.SHADED else solid
        for c in sets[name]:
            jobs[c.name] = (body, coat, shades, here)
    for name in v.ROLLING:
        # A wheel is shaded lying on its side, so that its shade is the same all the way round.
        for c in sets[name]:
            jobs[c.name] = (own[name], rolling, own[name].get("p") @ lying.T, (lying, np.zeros(3)))
    for c in sets["plain"]:
        jobs[c.name] = (None, plain(np.array(v.TONES[c.name][2], float), v.TONES[c.name][3]), solid, here)
    for c in sets["belt"]:
        jobs[c.name] = c.paint
    stone = np.asarray(bake.Image.open(tank.KEPT / "stone.png").convert("RGB"), float)
    picture = bake.sheet(every, v.SIZE, stone, jobs)
    poses, clips = movement(line, [(y * v.M, z * v.M, r * v.M) for _, y, z, r in v.PLACES], v.rig())
    copies = [level(k, vehicle(v, fine, sets)[0], line, belted(line, fine, v.BAR), every, v.SIZE, fine == NEAR) for k, fine in enumerate((NEAR, FAR))]
    return bake.pack(v.NAME, copies, picture, poses, manifest(v.NAME, poses.shape[1], len(poses), clips), v.SIZE, v.QUALITY)


def wrap(rounds):
    """A tight belt round some wheels, each (y, z, radius): its inner side, from the middle of its foot toward the nose."""
    a = np.linspace(0, math.tau, 721)[:-1]
    way = np.stack([np.sin(a), -np.cos(a)], -1)
    best = np.array([[w @ [y, z] + r for y, z, r in rounds] for w in way]).argmax(1)
    at = np.array([[rounds[k][0], rounds[k][1]] + w * rounds[k][2] for k, w in zip(best, way)])
    return at[np.r_[True, np.hypot(*np.diff(at, axis=0).T) > 1e-4]]


def rested(line, rollers, sag=0.018):
    """The same, its upper run laid over return rollers, each (y, the height of its top), from the nose back."""
    far = np.argmax(np.where(line[:, 1] > 0.6, np.hypot(*(np.roll(line, -1, 0) - line).T), 0))
    more = []
    for (y, z), after in zip(rollers, [*rollers[1:], None]):
        more += [(y + 0.05, z), (y - 0.05, z)]
        if after:
            more.append(((y + after[0]) / 2, (z + after[1]) / 2 - sag))
    return np.concatenate([line[:far + 1], more, line[far + 1:]])


def manifest(name, bones, rows, clips):
    old = json.loads(bake.git("7450f6e19f3f2c27316f774be2e4493509fe028f", f"assets/tabletop/unit-{name}/manifest.json"))
    return {**old, "bones": bones, "poses": rows, "clips": clips}
