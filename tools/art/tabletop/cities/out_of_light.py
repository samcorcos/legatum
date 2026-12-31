"""How a finer town model grows: where each corner of a finer town model starts, so that the detail grows out of the lighter model as the view nears.

The lighter town stays drawn while the finer one grows. A finer corner starts a little `UNDER` the surface of the lighter
model, at the place nearest to its own, with that surface's paint and light. So the first finer picture is the lighter one to the last pixel.
From there each corner moves to its own place, some parts sooner than others (`late`).

A part whose start would show, because it cuts across a gap or lies far from the lighter model, starts as one point instead.
What the lighter model has no trace of (jars, stalls, planting) also grows from a point, at its own foot."""
import math

import numpy as np

# How far a corner starts in from the lighter surface and how far down: the least of these that hides its faces. Many walls are thin,
# and some have no top of their own. And how far under the ground a floor starts.
UNDER, DEEP = ((0.05, 0), (0.07, 0.07), (0.09, 0.16), (0.09, 0.3), (0.2, 0.3), (0.35, 0.6)), 1.5
# The furthest a corner may move as it grows. Past that its part starts as a point.
FAR = 0.8
# A part at least this large belongs to the building itself, and grows first.
LARGE = 1.5
# The ways from which the view may look: turns, and heights above the ground in degrees.
TURNS, HEIGHTS = 9, (28, 50, 75)


def groups(count, sets):
    """A number for each of `count` things, the same for those that some row of `sets` ties together."""
    own = np.arange(count)
    while True:
        low = own[sets].min(1)
        new = own.copy()
        for k in range(sets.shape[1]):
            np.minimum.at(new, sets[:, k], low)
        new = new[new]
        if (new == own).all():
            return np.unique(own, return_inverse=True)[1].ravel()
        own = new


class Surface:
    """The lighter model as triangles."""

    def __init__(self, level):
        tris = np.asarray(level['tris'])
        self.p = np.asarray(level['pos'], float)[tris]
        self.uv = np.asarray(level['uv'], float)[tris]
        self.open = np.asarray(level['open'], float)[tris]
        self.normal = np.asarray(level['normal'], float)[tris]
        self.extra = np.asarray(level['extra'])[tris[:, 0]]
        way = np.cross(self.p[:, 1] - self.p[:, 0], self.p[:, 2] - self.p[:, 0])
        size = np.linalg.norm(way, axis=1)
        whole = size > 1e-9
        for name in ('p', 'uv', 'open', 'normal', 'extra'):
            setattr(self, name, getattr(self, name)[whole])
        way = way[whole] / size[whole, None]
        self.way = np.where(((way * self.normal.sum(1)).sum(1) < 0)[:, None], -way, way)
        self.patch = groups(len(level['pos']), tris)[tris[whole, 0]]

    def shares(self, q, which=None):
        """For each place the shares of the three corners at the nearest point of each triangle: (places, triangles, 3)."""
        a, b, c = (self.p[slice(None) if which is None else which, k] for k in range(3))
        ab, ac, ap = b - a, c - a, q[:, None] - a
        d1, d2 = (ap * ab).sum(2), (ap * ac).sum(2)
        aa, bb, cc = (ab * ab).sum(1), (ab * ac).sum(1), (ac * ac).sum(1)
        under = aa * cc - bb * bb
        v, w = (cc * d1 - bb * d2) / under, (aa * d2 - bb * d1) / under
        best = np.stack([1 - v - w, v, w], 2)
        inside = (best >= 0).all(2)
        far = np.where(inside, 0, np.inf)
        # Off the face, the nearest point is on one of its three edges.
        for i, j in ((0, 1), (0, 2), (1, 2)):
            m, n = (a, b, c)[i], (a, b, c)[j]
            t = np.clip(((q[:, None] - m) * (n - m)).sum(2) / ((n - m) ** 2).sum(1), 0, 1)
            gap = np.linalg.norm(m + (n - m) * t[..., None] - q[:, None], axis=2)
            better = ~inside & (gap < far)
            edge = np.zeros_like(best)
            edge[..., i], edge[..., j] = 1 - t, t
            best = np.where(better[..., None], edge, best)
            far = np.where(better, gap, far)
        return best

    def nearest(self, q):
        """The nearest place, the way out of it (of all faces that meet there) and how far off it is."""
        share = self.shares(q)
        at = np.einsum('qtk,tkx->qtx', share, self.p)
        gap = np.linalg.norm(at - q[:, None], axis=2)
        best = gap.argmin(1)
        spot = at[np.arange(len(q)), best]
        meets = np.linalg.norm(at - spot[:, None], axis=2) < 1e-3
        way = np.zeros((len(q), 3))
        for k in range(len(q)):
            own = np.unique(self.way[meets[k]].round(2), axis=0).sum(0)
            size = np.linalg.norm(own)
            way[k] = own / size if size > 0.2 else self.way[best[k]]
        return spot, way, gap[np.arange(len(q)), best], best

    def hides(self, q):
        """Whether the lighter model or the ground stands before each place, from wherever the view may look."""
        away = []
        for high in np.radians(HEIGHTS):
            for turn in (np.arange(TURNS) + 0.3) * math.tau / TURNS:
                away.append((math.cos(high) * math.cos(turn), math.cos(high) * math.sin(turn), math.sin(high)))
        hidden = q[:, 2] <= 0
        left = np.flatnonzero(~hidden)
        a, e1, e2 = self.p[:, 0], self.p[:, 1] - self.p[:, 0], self.p[:, 2] - self.p[:, 0]
        hidden[left] = True
        for way in np.array(away):
            if not len(left):
                break
            h = np.cross(way, e2)
            flat = (e1 * h).sum(1)
            use = abs(flat) > 1e-9
            f = 1 / flat[use]
            s = q[left][:, None] - a[use]
            u = f * np.einsum('qtx,tx->qt', s, h[use])
            across = np.cross(s, e1[use])
            v = f * (across @ way)
            t = f * np.einsum('qtx,tx->qt', across, e2[use])
            shut = ((u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6) & (t > 1e-4)).any(1)
            hidden[left[~shut]] = False
            left = left[shut]
        return hidden


def samples(points):
    """Places all over each triangle, corners and edges among them."""
    n = 3
    u, v = np.meshgrid(np.arange(n + 1) / n, np.arange(n + 1) / n)
    u, v = u[u + v <= 1.0001], v[u + v <= 1.0001]
    a, b, c = (points[:, k, None] for k in range(3))
    return a + (b - a) * u[None, :, None] + (c - a) * v[None, :, None]


def parts(level):
    """The part and the face of each corner: a part is what touches, a face what shares its corners."""
    pos, tris = np.asarray(level['pos'], float), np.asarray(level['tris'])
    spot = np.unique(pos.round(3), axis=0, return_inverse=True)[1].ravel()
    return groups(spot.max() + 1, spot[tris])[spot], groups(len(pos), tris)


def order(pos, part, dice, first=0.0):
    """When each part begins to grow, from 0 to 1: the building first, then what is on it, the smallest things last."""
    late = np.zeros(len(pos))
    for k in range(part.max() + 1):
        own = part == k
        size = np.linalg.norm(np.ptp(pos[own], axis=0))
        late[own] = 0.2 * dice.random() if size > LARGE else 0.25 + 0.75 * (0.35 * (1 - size / LARGE) + 0.65 * dice.random())
    return first + (1 - first) * late


class Colours:
    """The sheets of the two copies, small, to find on the lighter one the place most like a part of the finer one."""

    def __init__(self, fine, light, cell=16):
        self.fine, self.cell = np.asarray(fine.convert('RGB'), float), cell
        small = np.asarray(light.convert('RGB'), float)
        high, wide = (n // cell for n in small.shape[:2])
        cells = small[:high * cell, :wide * cell].reshape(high, cell, wide, cell, 3)
        # An even patch: between two materials the paint would run together.
        self.mean, self.rough = cells.mean((1, 3)).reshape(-1, 3), cells.std((1, 3)).sum(-1).ravel()
        self.at = np.stack([(np.tile(np.arange(wide), high) + 0.5) * cell / small.shape[1], (np.repeat(np.arange(high), wide) + 0.5) * cell / small.shape[0]], 1)

    def like(self, uv):
        high, wide = self.fine.shape[:2]
        x, y = np.clip((uv * (wide, high)).astype(int), 0, (wide - 1, high - 1)).T
        own = self.fine[y, x].mean(0)
        return self.at[(np.linalg.norm(self.mean - own, axis=1) + 0.5 * self.rough).argmin()]


def from_feet(level, colours, dice):
    """Each part grows from the point at its own foot, in about its own colour."""
    pos = np.asarray(level['pos'], float)
    part, _ = parts(level)
    start, uv = np.zeros_like(pos), np.zeros((len(pos), 2))
    for k in range(part.max() + 1):
        own = part == k
        low, high = pos[own].min(0), pos[own].max(0)
        start[own] = [*(low + high)[:2] / 2, low[2]]
        uv[own] = colours.like(np.asarray(level['uv'])[own])
    return dict(pos=start, normal=np.array(level['normal']), open=np.array(level['open']), uv=uv,
                extra=np.array(level['extra']), late=order(pos, part, dice))


def from_surface(level, light, colours, dice):
    """Each corner grows out of the lighter model. Also how large a share of the faces starts as a point."""
    out = from_feet(level, colours, dice)
    surface = Surface(light)
    pos, tris = np.asarray(level['pos'], float), np.asarray(level['tris'])
    part, face = parts(level)
    spots, back = np.unique(pos.round(4), axis=0, return_inverse=True)
    back = back.ravel()
    # The foot of a wall goes on down into the ground, further than the lighter one does. It keeps its depth.
    sunk = np.minimum(spots[:, 2], 0)
    asked = spots - sunk[:, None] * (0, 0, 1)
    near, way, gap = (np.concatenate(v) for v in zip(*(surface.nearest(q)[:3] for q in np.array_split(asked, max(1, len(spots) // 300)))))
    near[:, 2] += sunk
    count = face.max() + 1
    middle = np.array([pos[face == f].mean(0) for f in range(count)])
    looks = np.array([np.asarray(level['normal'], float)[face == f].mean(0) for f in range(count)])
    aside = np.concatenate([surface.nearest(q)[2] for q in np.array_split(middle, max(1, count // 300))])
    # A floor or a path rises out of the ground.
    low = (middle[:, 2] < aside) & (looks[:, 2] > 0.5)
    raised = ~low[face[tris[:, 0]]]
    under = np.zeros(len(spots), int)
    bad = np.zeros(len(tris), bool)
    todo = np.flatnonzero(raised)
    for step in range(3 * len(UNDER)):
        aside_by, down_by = np.array(UNDER)[under].T
        start = near - aside_by[:, None] * way - down_by[:, None] * (0, 0, 1)
        spread = samples(start[back[tris[todo]]])
        seen = ~np.concatenate([surface.hides(q) for q in np.array_split(spread.reshape(-1, 3), max(1, spread.size // 6000))])
        bad[todo] = seen.reshape(spread.shape[:2]).any(1)
        # Corners of what shows go further in, and with them all faces that they touch are looked at again.
        moved = np.unique(back[tris[bad & raised]])
        moved = moved[under[moved] < len(UNDER) - 1]
        if not len(moved):
            break
        under[moved] += 1
        todo = np.flatnonzero(raised & np.isin(back[tris], moved).any(1))
    bad |= raised & (gap[back[tris]].max(1) > FAR)
    pos_from = start[back]
    pos_from[low[face]] = pos[low[face]] * (1, 1, 0) - (0, 0, DEEP)
    lost = np.zeros(count, bool)
    lost[face[tris[bad][:, 0]]] = True
    # What starts as a point: small parts as a whole, and faces of the building one by one.
    size = np.array([np.linalg.norm(np.ptp(pos[part == k], axis=0)) for k in range(part.max() + 1)])
    alone = np.where(size[part] > LARGE, face + part.max() + 1, part)
    for k in np.unique(alone[lost[face]]):
        own = alone == k
        at = pos[own].mean(0)
        spot, out_of, gone, _ = surface.nearest(at[None])
        pos_from[own] = spot[0] - UNDER[1][0] * out_of[0] - (0, 0, UNDER[1][1]) if gone[0] < 2 * FAR else out['pos'][own]
    # The paint and the light of the surface where each face starts, all of a face from one patch of it.
    patch = np.unique(surface.patch, return_inverse=True)[1].ravel()
    for f in range(count):
        own = np.flatnonzero(face == f)
        if low[f]:
            continue
        share = surface.shares(middle[f][None])[0]
        gaps = np.linalg.norm(np.einsum('tk,tkx->tx', share, surface.p) - middle[f], axis=1)
        gaps = gaps + 0.5 * (1 - surface.way @ (looks[f] / max(np.linalg.norm(looks[f]), 1e-9)))
        which = np.flatnonzero(patch == patch[gaps.argmin()])
        share = surface.shares(pos_from[own], which)
        at = np.einsum('qtk,tkx->qtx', share, surface.p[which])
        best = np.linalg.norm(at - pos_from[own][:, None], axis=2).argmin(1)
        share, which = share[np.arange(len(own)), best], which[best]
        out['uv'][own] = np.einsum('qk,qkx->qx', share, surface.uv[which])
        out['open'][own] = np.einsum('qk,qk->q', share, surface.open[which])
        turned = np.einsum('qk,qkx->qx', share, surface.normal[which])
        out['normal'][own] = turned / np.linalg.norm(turned, axis=1, keepdims=True)
        out['extra'][own] = surface.extra[which]
    out['pos'] = pos_from
    area = np.linalg.norm(np.cross(pos[tris[:, 1]] - pos[tris[:, 0]], pos[tris[:, 2]] - pos[tris[:, 0]]), axis=1)
    return out, float(area[lost[face[tris[:, 0]]]].sum() / area.sum())
