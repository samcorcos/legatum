#!/usr/bin/env python3
"""Cut a 3D town pack into the lots a town is laid out from (issue 3443).

A pack was built as one round town: `town` with its houses and trees, `less`, `more`, `early` and `late` with the houses only
some cities have, and a disc under them in six parts (`side0`-`side5`, `road0`-`road5`). This keeps every house and tree as
it was made, drops the disc, and gives each lot (a building with whatever stands at its walls) a model of its own, counted
from the lot's own middle and standing on the ground. `towns.rs` lays the lots out. The walls stay as they are.

    python3 tools/art/town_lots.py assets/tabletop/town-*   # in place; a pack that has lots is left alone
"""
import hashlib
import json
import sys
from pathlib import Path

import numpy as np

CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
PARTS = ["town", "less", "more", "early", "late"]
# A thing covers this much ground before it counts as a building with a lot of its own.
BUILDING = 5.0
# How far from a building's walls a tree or a jar may stand and still go with it.
YARD = 1.6
# A building that covers this much is a landmark, and so is one this high.
LANDMARK, TOWER = 24.0, 8.0
# How deep a foot stands in the ground, so that a slope shows no gap.
SUNK = 0.12


def find(parent, a):
    while parent[a] != a:
        parent[a] = parent[parent[a]]
        a = parent[a]
    return a


def two_ways(outline):
    """The two ways the sides of a four-sided plan run, or None for a plan of another shape."""
    if len(outline) < 4:
        return None
    edges = np.roll(outline, -1, axis=0) - outline
    long = np.hypot(*edges.T)
    unit = edges / long[:, None]
    ways = []
    for k in np.argsort(-long):
        if all(abs(unit[k] @ w) < 0.8 for w in ways):
            ways.append(unit[k])
    # Two ways and hardly anything between them: cut corners and steps are short.
    along = np.abs(unit @ np.array(ways[:2]).T).max(1) > 0.97
    return np.array(ways[:2]) if len(ways) > 1 and long[along].sum() > 0.8 * long.sum() else None


def squared(outline, back):
    """What makes a building's plan square, after `back` has turned it. Some were made as slanted as a painting shows them,
    which nobody could see until they turned."""
    pair = two_ways(outline)
    if pair is None:
        return np.eye(2)
    one, two = pair @ back
    if abs(one[0]) < abs(two[0]):
        one, two = two, one
    # The side along the front keeps its place if it lies there, else the other one does.
    if abs(one[1]) < abs(two[0]):
        lean = np.array([[1, 0], [-two[0] / two[1], 1]])
    else:
        lean = np.array([[1, -one[1] / one[0]], [0, 1]])
    return lean if abs(lean - np.eye(2)).max() > 0.03 else np.eye(2)


def shells(corners, triangles):
    """The connected pieces, as a number a corner. Corners at one place are one: seams of paint split them."""
    _, same = np.unique(np.round(corners["p"], 3), axis=0, return_inverse=True)
    same = same.ravel()
    parent = list(range(same.max() + 1))
    for a, b, c in same[triangles]:
        a, b, c = find(parent, a), find(parent, b), find(parent, c)
        parent[b] = a
        parent[find(parent, c)] = a
    roots = np.array([find(parent, i) for i in range(len(parent))])
    return np.unique(roots[same], return_inverse=True)[1].ravel()


def boxes(points, label):
    return np.array([[points[label == k].min(0), points[label == k].max(0)] for k in range(label.max() + 1)])


def merge(parent, box):
    roots = np.array([find(parent, i) for i in range(len(parent))])
    label = np.unique(roots, return_inverse=True)[1].ravel()
    joined = np.array([[box[label == k, 0].min(0), box[label == k, 1].max(0)] for k in range(label.max() + 1)])
    return label, joined


def hull(points):
    """The outline of some points over the ground, counter-clockwise."""
    points = sorted(set(map(tuple, np.round(points[:, :2], 3))))
    if len(points) < 3:
        return np.array(points)
    halves = []
    for way in (points, points[::-1]):
        half = []
        for p in way:
            while len(half) > 1 and cross(half[-2], half[-1], p) <= 0:
                half.pop()
            half.append(p)
        halves += half[:-1]
    return np.array(halves)


def cross(a, b, p):
    return (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])


def area_of(shape):
    if len(shape) < 3:
        return 0.0
    x, y = np.asarray(shape).T
    return 0.5 * abs(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1)))


def shared_area(one, other):
    """How much ground two outlines share."""
    shape = [tuple(p) for p in one]
    for a, b in zip(other, np.roll(other, -1, axis=0)):
        out = []
        for p, q in zip(shape, shape[1:] + shape[:1]):
            dp, dq = cross(a, b, p), cross(a, b, q)
            if dp >= 0:
                out.append(p)
            if dp * dq < 0:
                t = dp / (dp - dq)
                out.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])))
        shape = out
        if len(shape) < 3:
            return 0.0
    return area_of(shape)


def sides(shape):
    """The narrowest rectangle round an outline: how far it is turned, and its size."""
    best = None
    for a, b in zip(shape, np.roll(shape, -1, axis=0)):
        turn = np.arctan2(b[1] - a[1], b[0] - a[0])
        c, s = np.cos(turn), np.sin(turn)
        size = np.ptp(shape @ np.array([[c, -s], [s, c]]), axis=0)
        if best is None or size[0] * size[1] < best[1][0] * best[1][1] - 1e-6:
            best = (turn, size)
    return best


def facing(shape, middle, landmark=False):
    """How far a building is turned from facing south. The narrowest
    rectangle round it gives its sides. The towns were made with their fronts to the square, so the front looks that way, and
    a landmark's to the player."""
    best = sides(shape)[0] if len(shape) > 2 else 0.0
    # At a turn of 0 the front looks south, along +y.
    turns = [best + k * np.pi / 2 for k in range(4)]
    home = -np.asarray(middle) / max(np.hypot(*middle), 1e-6)
    if landmark:
        home = home + [0, 2]
    return max(turns, key=lambda t: np.dot(home, [-np.sin(t), np.cos(t)]))


def things(box, outlines):
    """Pieces that stand in one another are one thing: a roof and its walls, a nave and its dome."""
    size = box[:, 1] - box[:, 0]
    area = np.maximum(size[:, 0], 0.05) * np.maximum(size[:, 1], 0.05)
    parent = list(range(len(box)))
    for i in range(len(box)):
        over = np.minimum(box[i, 1], box[:, 1]) - np.maximum(box[i, 0], box[:, 0])
        shared = np.maximum(over[:, 0], 0) * np.maximum(over[:, 1], 0) / np.minimum(area, area[i])
        for j in np.where((shared > 0.08) & (over[:, 2] > -0.25))[0]:
            thin = min(area_of(outlines[i]), area_of(outlines[j]))
            if thin < 0.2 and shared[j] > 0.45 or shared_area(outlines[i], outlines[j]) > 0.12 * max(thin, 0.2):
                parent[find(parent, int(j))] = find(parent, i)
    label, joined = merge(parent, box)
    # What hangs in the air, a crown whose trunk is thin, belongs to the nearest thing that stands.
    parent = list(range(len(joined)))
    stands = np.where(joined[:, 0, 2] < 1.2)[0]
    for i in np.where(joined[:, 0, 2] >= 1.2)[0]:
        parent[i] = int(min(stands, key=lambda j: gap(joined[i], joined[j]) + 0.01 * np.hypot(*(joined[i] - joined[j]).mean(0)[:2])))
    again, joined = merge(parent, joined)
    return again[label], joined


def gap(a, b):
    return np.hypot(*np.maximum(np.maximum(a[0, :2] - b[1, :2], b[0, :2] - a[1, :2]), 0))


def apart(one, other):
    """How far apart two outlines lie."""
    if shared_area(one, other) > 0:
        return 0.0
    far = np.inf
    for a, b in ((one, other), (other, one)):
        for p, q in zip(b, np.roll(b, -1, axis=0)):
            d = q - p
            t = np.clip(((a - p) @ d) / max(d @ d, 1e-9), 0, 1)
            far = min(far, np.hypot(*(a - p - t[:, None] * d).T).min())
    return far


def lots(box, outlines, ground):
    """Which lot each thing goes with, and which things lead one."""
    size = box[:, 1] - box[:, 0]
    area = size[:, 0] * size[:, 1]
    low = box[:, 0, 2] < 1.2
    lead = [i for i in np.argsort(-area) if area[i] > BUILDING and size[i, 2] > 0.8 and low[i]]
    parent = list(range(len(box)))
    # A landmark keeps what was built with it: a nave its dome, a railway station its platforms and its trains.
    narrow = [sides(o)[1].min() < 1.7 if len(o) > 2 else True for o in outlines]
    for mark in [i for i in lead if ground[i] > LANDMARK or size[i, 2] > TOWER]:
        if parent[mark] != mark:
            continue
        members = [mark]
        for m in members:
            for j in lead:
                if parent[j] == j and j not in members and size[j, 2] > 0.8 and ground[j] <= ground[mark]:
                    if apart(outlines[m], outlines[j]) < (1.4 if narrow[j] and ground[mark] > LANDMARK else 0.12):
                        parent[j] = mark
                        members.append(j)
    lead = [i for i in lead if parent[i] == i]
    for i in range(len(box)):
        if i in lead or parent[i] != i:
            continue
        near = min(lead, key=lambda j: gap(box[i], box[j]), default=None)
        # What hangs in the air belongs to whatever is nearest.
        if near is not None and (gap(box[i], box[near]) < YARD or not low[i]):
            parent[i] = near
    # What is left are trees and small things: those that stand close together stay together.
    left = [i for i in range(len(box)) if parent[i] == i and i not in lead]
    for n, i in enumerate(left):
        for j in left[:n]:
            a, b = find(parent, i), find(parent, j)
            if a != b and gap(box[i], box[j]) < 0.8:
                group = [k for k in left if find(parent, k) in (a, b)]
                wide = box[group, 1].max(0) - box[group, 0].min(0)
                if max(wide[:2]) < 5:
                    parent[b] = a
    return parent, set(lead)


def cut(corners, order, levels):
    """One part of a pack as lots: for each, its finest things first, a list of (corners, triangles) a level."""
    get = lambda l: (
        corners[l["corners"][0] : sum(l["corners"])].copy(),
        order[l["indices"][0] : sum(l["indices"])].astype(int).reshape(-1, 3),
    )
    fine, triangles = get(levels[0])
    shell = shells(fine, triangles)
    outlines = [hull(fine["p"][shell == k]) for k in range(shell.max() + 1)]
    thing, box = things(boxes(fine["p"], shell), outlines)
    shape = lambda k: outlines[max(np.where(thing == k)[0], key=lambda n: area_of(outlines[n]))]
    walls = [shape(k) for k in range(len(box))]
    whole = lambda k: np.concatenate([outlines[n] for n in np.where(thing == k)[0]])
    size_of = lambda k: area_of(hull(whole(k)))
    parent, lead = lots(box, walls, [size_of(k) for k in range(len(box))])
    owner = np.array([find(parent, i) for i in range(len(box))])
    out = {}
    for root in sorted(set(owner)):
        own = owner == root
        body = box[root] if root in lead else np.array([box[own, 0].min(0), box[own, 1].max(0)])
        # Trees beside a building don't count toward its size.
        solid = [n for n in range(len(thing)) if owner[thing[n]] == root and area_of(outlines[n]) > 1]
        if root not in lead or not solid:
            solid = [n for n in range(len(thing)) if owner[thing[n]] == root]
        points = fine["p"][np.isin(shell, solid), :2]
        turn = facing(walls[root], (body[0, :2] + body[1, :2]) / 2, size_of(root) > LANDMARK)
        c, s = np.cos(turn), np.sin(turn)
        # Turned back so that it faces south.
        back = np.array([[c, -s], [s, c]])
        plan = max((outlines[n] for n in solid if two_ways(outlines[n]) is not None), key=area_of, default=[])
        lean = squared(plan, back) if root in lead and area_of(plan) > 1 else np.eye(2)
        # A normal leans the other way.
        tilt = back @ np.linalg.inv(lean).T
        back = back @ lean
        flat = points @ back
        middle = (flat.min(0) + flat.max(0)) / 2
        half = np.ptp(flat, axis=0) / 2
        out[root] = {"middle": middle, "back": back, "tilt": tilt, "half": half, "lead": root in lead, "levels": []}
    for n, level in enumerate(levels):
        part, tri = (fine, triangles) if n == 0 else get(level)
        label = shells(part, tri)
        if n == 0:
            which = thing[label]
        else:
            # The lighter copy has pieces of its own: each goes with the thing that covers its middle, or the nearest.
            own = boxes(part["p"], label)
            middle = own.mean(1)
            away = np.maximum(np.maximum(box[None, :, 0] - middle[:, None], middle[:, None] - box[None, :, 1]), 0)
            size = np.prod(box[:, 1] - box[:, 0] + 0.1, 1)
            which = np.lexsort((np.broadcast_to(size, away.shape[:2]), np.round(np.linalg.norm(away, axis=2), 2)))[:, 0][label]
        for root, lot in out.items():
            mine = owner[which] == root
            keep = mine[tri[:, 0]]
            if not keep.any():
                continue
            new = np.cumsum(mine) - 1
            own = part[mine].copy()
            # Each thing comes down to the ground by itself: the disc's top was uneven.
            foot = box[which[mine], 0, 2]
            down = np.where(foot < 1.2, foot, box[root, 0, 2]) + SUNK
            own["p"][:, 2] -= down
            own["p"][:, :2] = own["p"][:, :2] @ lot["back"] - lot["middle"]
            way = own["n"][:, :3].astype(float)
            way[:, :2] = way[:, :2] @ lot["tilt"]
            own["n"][:, :3] = np.round(127 * way / np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-6))
            lot["levels"].append((own, new[tri[keep]]))
    return list(out.values())


def convert(folder):
    listed = json.loads((folder / "manifest.json").read_text())
    if "lots" in listed:
        return print(f"{folder.name}: has its lots")
    corners = np.fromfile(folder / "mesh.v", CORNER)
    order = np.fromfile(folder / "mesh.i", "<u2")
    models, table, v, i = {}, [], [], []
    count = [0, 0]

    def add(name, levels):
        rows = []
        for own, tri in levels:
            rows.append({"corners": [count[0], len(own)], "indices": [count[1], tri.size]})
            v.append(own)
            i.append(tri.astype("<u2").ravel())
            count[0] += len(own)
            count[1] += tri.size
        points = np.concatenate([l[0]["p"] for l in levels])
        reach = float(np.hypot(points[:, 0], points[:, 1]).max())
        models[name] = {"high": round(float(points[:, 2].max()), 3), "levels": rows, "radius": round(reach, 3)}

    for part in PARTS:
        if part not in listed["models"]:
            continue
        for n, lot in enumerate(cut(corners, order, listed["models"][part]["levels"])):
            name = f"{part}-{n:02}"
            add(name, lot["levels"])
            row = {"model": name, "part": part, "half": [round(float(h), 2) for h in lot["half"]]}
            row["from"] = round(float(np.hypot(*lot["middle"])), 2)
            row["house"] = lot["lead"]
            table.append(row)
    for name in ("wall", "gate"):
        if name in listed["models"]:
            levels = []
            for l in listed["models"][name]["levels"]:
                own = corners[l["corners"][0] : sum(l["corners"])]
                levels.append((own, order[l["indices"][0] : sum(l["indices"])].reshape(-1, 3)))
            add(name, levels)
    np.concatenate(v).tofile(folder / "mesh.v")
    np.concatenate(i).tofile(folder / "mesh.i")
    listed["models"], listed["lots"] = models, table
    listed["sha256"] = {n: hashlib.sha256((folder / n).read_bytes()).hexdigest() for n in listed["sha256"]}
    (folder / "manifest.json").write_text(json.dumps(listed, sort_keys=True) + "\n")
    houses = sum(r["house"] for r in table)
    print(f"{folder.name}: {houses} buildings and {len(table) - houses} stands of trees, {count[1] // 3} triangles")


if __name__ == "__main__":
    for path in sys.argv[1:]:
        if Path(path).name != "town-walls":
            convert(Path(path))
