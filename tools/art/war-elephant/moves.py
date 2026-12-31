"""How the War Elephant and its two men move: every bone of every row, from the joints in parts.json. NumPy only.

Used by build.py (rest, march, strike and fall) and by tools/art/tabletop/idle.py (the standing clip). Pack axes: x to its left,
y ahead, z up. A leg or an arm is two bones between a joint that its body carries and an end that is told where to be, so a foot
that bears weight never leaves its place on the stone and a hand never leaves what it holds.
"""

import json
from pathlib import Path

import numpy as np

PARTS = json.loads((Path(__file__).resolve().parent / "parts.json").read_text())
BONES = PARTS["bones"]
JOINTS = {k: np.array(v, float) for k, v in PARTS["joints"].items()}
CREW = PARTS["crew"]
LEGS = PARTS["legs"]
RIGHT, LEFT = -1, 1


def ease(x, a, b):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def spin(axis, degrees):
    """A 3x3 turn. x: nose down for a positive turn; y: over to its right; z: to its right."""
    a = np.radians(degrees)
    c, s = np.cos(a), np.sin(a)
    i, j = {"x": (1, 2), "y": (2, 0), "z": (0, 1)}[axis]
    m = np.eye(3)
    m[i, i] = m[j, j] = c
    m[i, j], m[j, i] = s, -s
    return m


def hung(parent, joint, turns=(), shift=(0, 0, 0)):
    """What hangs at a joint of a bone that has moved, turned about it by (axis, degrees) pairs."""
    r = np.eye(3)
    for axis, degrees in turns:
        r = r @ spin(axis, degrees)
    m = np.eye(4)
    m[:3, :3] = r
    m[:3, 3] = joint - r @ joint + np.asarray(shift, float)
    return parent @ m


def at(m, p):
    return m[:3, :3] @ p + m[:3, 3]


def onto(a, b):
    """The shortest turn from one direction to another."""
    a, b = unit(np.asarray(a, float)), unit(np.asarray(b, float))
    v, c = np.cross(a, b), a @ b
    if c < -0.9999:
        side = unit(np.cross(a, [1.0, 0, 0] if abs(a[0]) < 0.9 else [0, 1.0, 0]))
        return 2 * np.outer(side, side) - np.eye(3)
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


def bend(start, goal, upper, lower, pole):
    """Where the middle joint of two bones lies, on the side of `pole`, and the end they reach."""
    d = goal - start
    far = np.clip(np.linalg.norm(d), abs(upper - lower) + 1e-3, (upper + lower) * 0.99999)
    n = unit(d)
    x = (upper**2 - lower**2 + far**2) / (2 * far)
    side = unit(pole - n * (pole @ n))
    return start + n * x + side * np.sqrt(max(upper**2 - x**2, 0)), start + n * far


def chain(rest, new):
    """The two bones' matrices that take three joints from their rest to new places, without a twist about either."""
    out = []
    hinge = [unit(np.cross(q[1] - q[0], q[2] - q[1])) for q in (rest, new)]
    for k in (0, 1):
        frames = []
        for q, h in zip((rest, new), hinge):
            way = unit(q[k + 1] - q[k])
            frames.append(np.stack([way, h, np.cross(way, h)], 1))
        m = np.eye(4)
        m[:3, :3] = frames[1] @ frames[0].T
        m[:3, 3] = new[k] - m[:3, :3] @ rest[k]
        out.append(m)
    return out


# The men at rest

UPPER, FORE, GRIP = 0.285, 0.25, 0.085  # metres: shoulder to elbow, elbow to wrist, wrist to the middle of a closed hand
SHOULDER = np.array([0.172, 0.0, 0.425])  # from between the hips
WAIST, NAPE = np.array([0, -0.01, 0.06]), np.array([0, 0.0, 0.52])


def torso(who):
    """From metres about his hips to the pack's units, at rest."""
    c = CREW[who]
    r = spin("x", c["lean"]) * c["scale"]
    return r, np.array(c["hips"], float)


def body_point(who, p):
    r, hips = torso(who)
    return np.asarray(p, float) @ r.T + hips


def arms(who):
    """Each arm's rest: shoulder, elbow, wrist, the middle of the hand, and which way the elbow points."""
    c, out = CREW[who], {}
    for side, name in ((RIGHT, "right"), (LEFT, "left")):
        k = c[name]
        s = body_point(who, SHOULDER * [side, 1, 1])
        hand = np.array(k["hand"], float)
        way = unit(np.array(k["way"], float)) if "way" in k else None
        ahead = unit(np.array(k["ahead"], float))
        if way is not None:
            ahead = unit(ahead - way * (ahead @ way))
        wrist = hand - ahead * GRIP * c["scale"]
        elbow, end = bend(s, wrist, UPPER * c["scale"], FORE * c["scale"], np.array(k["elbow"], float))
        assert np.linalg.norm(end - wrist) < 1e-6, f"{who}: his {name} hand is out of reach"
        out[name] = dict(joints=np.stack([s, elbow, wrist]), hand=hand, ahead=ahead, way=way, pole=np.array(k["elbow"], float))
    return out


ARMS = {who: arms(who) for who in ("mahout", "warrior")}


def arm(out, who, name, chest, hand, pole=None, arms=ARMS):
    """His arm from a chest that has moved to a hand that has. A hand too far is drawn in along with what it holds."""
    a, c = arms[who][name], CREW[who]
    s, w = at(chest, a["joints"][0]), at(hand, a["joints"][2])
    p = chest[:3, :3] @ a["pole"] if pole is None else np.asarray(pole, float)
    elbow, end = bend(s, w, UPPER * c["scale"], FORE * c["scale"], p)
    hand = hand.copy()
    hand[:3, 3] += end - w
    out[f"{who}.{name}.upper"], out[f"{who}.{name}.fore"] = chain(a["joints"], np.stack([s, elbow, end]))
    return hand


def held(who, place, way, chest):
    """The matrix of a right hand that is at `place` and holds its shaft along `way`."""
    a = ARMS[who]["right"]
    r = onto(chest[:3, :3] @ a["way"], way) @ chest[:3, :3]
    m = np.eye(4)
    m[:3, :3] = r
    m[:3, 3] = place - r @ a["hand"]
    return m


def rows_of(men, animal=None, feet=None, *, standing=None, arms=ARMS):
    """One row. `animal` holds turns by bone and `body`, a matrix; `men` what each man does; `feet` each foot's shift and tip."""
    def pivot(bone, point):
        return point if standing is None else at(standing[bone], point)

    animal, feet = animal or {}, feet or {}
    out = {"stone": np.eye(4)}
    body = out["body"] = animal.get("body", np.eye(4))
    for name, parent in PARTS["parents"].items():
        out[name] = hung(out[parent], pivot(name, JOINTS[name]), animal.get(name, ()))
    for name, rest in LEGS.items():
        rest = np.array(rest, float)
        shift, tip, carried = feet.get(name, ((0, 0, 0), 0, None))
        sole = np.eye(4) if carried is None else carried
        foot = hung(sole, rest[2], [("x", tip)], shift)
        hip, ankle = at(body, rest[0]), at(foot, rest[2])
        # The hind knee points ahead, the fore one back, as an elephant's wrist does when the foot leaves the ground.
        pole = body[:3, :3] @ unit(rest[1] - (rest[0] + rest[2]) / 2 + [0, 0.0, 0])
        way = np.array([0, 1.0 if "hind" in name else -1.0, 0])
        pole = pole if carried is not None else unit(pole + 3 * way * ease(np.linalg.norm(shift), 0, 1.5))
        knee, end = bend(hip, ankle, np.linalg.norm(rest[1] - rest[0]), np.linalg.norm(rest[2] - rest[1]), pole)
        out[name + ".upper"], out[name + ".lower"] = chained(rest, np.stack([hip, knee, end]))
        out[name + ".foot"] = foot
    for who, seat, rests in (("mahout", "body", "head"), ("warrior", "howdah", "howdah")):
        m = men.get(who, {})
        chest = out[who] = hung(out[seat], pivot(who, body_point(who, WAIST)), m.get("lean", ()), m.get("shift", (0, 0, 0)))
        out[who + ".head"] = hung(chest, pivot(who + ".head", body_point(who, NAPE)), m.get("head", ()))
        a = arms[who]["right"]
        if "place" in m:
            hand = held(who, at(out[seat], np.array(m["place"], float)), out[seat][:3, :3] @ unit(np.array(m["way"], float)), chest)
        else:
            hand = hung(chest, a["hand"], m.get("hand", ()))
        out[who + ".right.hand"] = arm(out, who, "right", chest, hand, m.get("pole"), arms)
        # The other hand rests on the animal or on the rail, and stays there unless he lets go.
        free = m.get("free")
        slide = m.get("slide", (0, 0, 0))
        left = hung(out[rests], np.zeros(3), (), slide) if free is None else hung(chest, ARMS[who]["left"]["hand"], (), free)
        out[who + ".left.hand"] = arm(out, who, "left", chest, left, arms=arms)
    # In steps that move no corner by more than 0.02: what stays where it is stays there to the last bit, and the file packs to half.
    steps = np.array([4096, 4096, 4096, 256.0])
    return np.stack([np.round(out[name][:3] * steps) / steps + 0.0 for name in BONES])


def chained(rest, new):
    """As `chain`, for a leg that is nearly straight at rest: its hinge is always the line from side to side."""
    out = []
    for k in (0, 1):
        a, b = rest[k + 1] - rest[k], new[k + 1] - new[k]
        m = np.eye(4)
        m[:3, :3] = onto(a, b)
        m[:3, 3] = new[k] - m[:3, :3] @ rest[k]
        out.append(m)
    return out


def keyed(t, times, values):
    """A smooth line through the values with an easy speed at each: Fritsch-Carlson, so that it never overshoots."""
    x, y = np.asarray(times, float), np.asarray(values, float)
    flat = y.ndim == 1
    y = y[:, None] if flat else y
    h, d = np.diff(x)[:, None], np.diff(y, axis=0) / np.diff(x)[:, None]
    m = np.zeros_like(y)
    a, b = d[:-1], d[1:]
    same = a * b > 0
    m[1:-1] = np.where(same, 2 * a * b / np.where(same, a + b, 1), 0)
    k = int(np.clip(np.searchsorted(x, t, "right") - 1, 0, len(x) - 2))
    s = float(np.clip((t - x[k]) / h[k, 0], 0, 1))
    v = (
        (1 + 2 * s) * (1 - s) ** 2 * y[k]
        + s * (1 - s) ** 2 * h[k] * m[k]
        + s * s * (3 - 2 * s) * y[k + 1]
        + s * s * (s - 1) * h[k] * m[k + 1]
    )
    return float(v[0]) if flat else v


def wave(t, times=1, late=0.0):
    return np.sin(2 * np.pi * (times * t - late))


def beats(t):
    """Two beats in the first two thirds of the clip, then rest."""
    t = t % 1 * 1.5
    return np.sin(2 * np.pi * t) ** 2 if t < 1 else 0.0


# The clips


def still():
    return rows_of({})


def strike(count, hit):
    """It gathers itself with its head low, stamps, and throws its tusks up into the blow. The driver sits back with the goad raised
    and brings it down with the blow; the soldier turns to his right and thrusts down over the rail. Each comes back in his own time."""
    times = [0, 0.09, 0.2, hit, 0.46, 0.62, 0.8, 1]
    rows = []
    rest = {who: ARMS[who]["right"]["hand"] for who in ARMS}
    ways = {who: ARMS[who]["right"]["way"] for who in ARMS}
    for t in np.linspace(0, 1, count):
        k = lambda *v, late=0.0: keyed(max(t - late * ease(t, 0, 0.12) * ease(t, 1, 0.8), 0), times, v)  # noqa: E731, B023
        body = hung(np.eye(4), np.array([0, -7.0, 13.0]), [("x", k(0, 1.0, 2.6, -2.6, -2.0, 0.2, 0.3, 0)), ("z", k(0, -0.6, -1.4, 1.4, 1.0, 0, 0, 0))],
                    (0, k(0, -0.6, -1.25, 1.7, 1.75, 0.8, 0.15, 0), k(0, -0.2, -0.55, -0.1, -0.3, -0.2, -0.05, 0)))
        curl = lambda late: k(0, 5, 15, -15, -21, -5, 3, 0, late=late)  # noqa: E731, B023
        flare = k(0, 3, 6, 14, 17, 9, 3, 0, late=0.02)
        animal = {
            "body": body,
            "head": [("x", k(0, 6, 15, -17, -14, -4, 1.5, 0)), ("z", k(0, 2, 5, -6, -3, 1.5, 0.5, 0)), ("y", k(0, 0, -3, 4, 2, 0, 0, 0))],
            "ear.left": [("z", -flare)],
            "ear.right": [("z", flare)],
            "trunk.base": [("x", curl(0.0))],
            "trunk.middle": [("x", curl(0.03)), ("z", k(0, 0, -4, 8, 5, -3, 0, 0, late=0.03))],
            "trunk.tip": [("x", 1.5 * curl(0.06)), ("z", k(0, 0, -8, 12, 9, -5, 0, 0, late=0.06))],
            "tail": [("x", k(0, 2, 7, -26, -20, -8, 3, 0, late=0.03)), ("y", k(0, 0, 6, -8, 6, -3, 0, 0))],
            "howdah": [("x", k(0, -0.5, -1.2, 1.6, 0.9, -0.3, 0, 0, late=0.02))],
        }
        # One forefoot comes up as it gathers and is down again just before the blow.
        up = ease(t, 0.06, 0.18) * ease(t, hit - 0.01, hit - 0.1)
        feet = {"fore.right": ((0, 0.7 * up, 2.3 * up), -14 * up, None)}
        men = {
            "mahout": {
                # The head comes up under his hand, which slides ahead over the brow.
                "slide": (0, k(0, 0, 0, 1.9, 1.7, 0.4, 0, 0), k(0, 0, 0, -0.35, -0.3, 0, 0, 0)),
                "lean": [("x", k(0, -4, -9, 12, 10, 3, -1, 0, late=0.01)), ("z", k(0, 4, 10, -12, -9, -2, 0, 0))],
                "head": [("x", k(0, 3, 6, -9, -8, -2, 0, 0, late=0.02)), ("z", k(0, -3, -8, 9, 7, 1, 0, 0))],
                "place": rest["mahout"] + k((0, 0, 0), (-0.5, -0.8, 1.7), (-0.9, -1.4, 3.6), (0.7, 2.7, 1.0), (0.8, 2.9, 0.6), (0.2, 1.0, 0.8), (0, 0.1, 0.1), (0, 0, 0)),
                "way": k(ways["mahout"], (-0.05, 0.05, 1), (-0.15, -0.45, 0.9), (0.38, 0.92, -0.05), (0.38, 0.9, -0.12), (0.3, 0.75, 0.5), (0.28, 0.45, 0.85), ways["mahout"]),
            },
            # Out over the rail on his right and down past the elephant's shoulder: well clear of the driver, from any side.
            "warrior": {
                "lean": [("z", k(0, 10, 24, 38, 36, 20, 5, 0)), ("x", k(0, -2, -5, 15, 13, 5, 0, 0, late=-0.01))],
                "head": [("x", k(0, 2, 5, -4, -4, -2, 0, 0)), ("z", k(0, 8, 16, 2, 2, 3, 0, 0)), ("y", k(0, 0, 0, -9, -9, -3, 0, 0))],
                "place": rest["warrior"] + k((0, 0, 0), (-2.6, 0.2, 3.4), (-1.5, -3.0, 3.4), (-3.9, 1.4, 0.4), (-3.8, 1.3, 0.2), (-3.0, 1.2, 4.0), (-0.5, 0.2, 3.6), (0, 0, 0)),
                "way": k(ways["warrior"], (-0.30, 0.65, 0.70), (-0.72, 0.64, -0.26), (-0.55, 0.60, -0.58), (-0.55, 0.60, -0.58), (-0.36, 0.62, 0.68), (-0.2, 0.16, 0.96), ways["warrior"]),
                "pole": k(ARMS["warrior"]["right"]["pole"], (-0.8, -0.8, -0.4), (-0.6, -1, -0.2), (-0.3, -1, -0.5), (-0.3, -1, -0.5), (-0.5, -0.8, -0.6), (-0.6, -0.6, -0.9), ARMS["warrior"]["right"]["pole"]),
            },
        }
        rows.append(rows_of(men, animal, feet))
    return np.array(rows)


def sole(name, body, turn, loose, place):
    """Where a foot is as its weight comes off it: on its own spot of the stone, or carried by the body at `place` from its rest."""
    ankle = np.array(LEGS[name][2], float)
    goal = (1 - loose) * ankle + loose * at(body, ankle + place)
    return hung(np.eye(4), ankle, [("y", turn * loose)], goal - ankle)


def fall(count):
    """Its legs give before it goes over: the forequarters drop, the left knees fold on feet that stay where they stood, and it rolls
    down over them onto its left side. The right feet are pulled off the stone late, and sink back once it lies. The men brace against
    the roll while they can, the soldier longer than the driver, and are thrown over as it lands. It lies by share 0.62, still, before
    the renderer lets the fallen sink (from 0.66)."""
    rows = []
    middle = np.array([0, -6.0, 21.0])
    times = [0, 0.08, 0.18, 0.28, 0.38, 0.48, 0.55, 0.61, 0.68, 0.8, 1]
    # From 0.75 on it lies as it is: rows that are alike also pack to nothing.
    for t in np.minimum(np.linspace(0, 1, count), 0.75):
        k = lambda *v, late=0.0: keyed(max(t - late * ease(t, 0, 0.1), 0), times, v)  # noqa: E731, B023
        turn = k(0, 0.6, -2.5, -10, -24, -47, -68, -86, -83.5, -85, -85)
        body = hung(np.eye(4), middle, [("y", turn), ("x", k(0, -1.5, 3.5, 8, 7, 3, 1, 0, 0, 0, 0)), ("z", k(0, 0, 1, 2, 3, 4, 4, 3, 3, 3, 3))],
                    (k(0, -0.4, -0.2, 0.8, 2.2, 3.6, 4.4, 4.6, 4.4, 4.4, 4.4), 0, k(0, 0.2, -1.2, -3.2, -4.8, -6.2, -7.6, -10.0, -9.7, -9.9, -9.9)))
        head = [("x", k(0, -6, -3, 9, 12, 6, 0, -2, 2, 1, 1, late=0.02)), ("y", k(0, 0, 1, 4, 7, 8, 7, 4, 0, 1, 1, late=0.02)), ("z", k(0, 3, 5, 3, -2, -5, -4, 0, 2, 1, 1))]
        curl = lambda late: k(0, -10, -16, -8, 4, 10, 6, 1, 11, 9, 10, late=late)  # noqa: E731, B023
        flap = k(0, 6, 14, 12, 15, 18, 17, 8, 12, 9, 9, late=0.02)
        animal = {
            "body": body,
            "head": head,
            "trunk.base": [("x", curl(0.03))],
            "trunk.middle": [("x", 1.3 * curl(0.06))],
            "trunk.tip": [("x", 1.7 * curl(0.09))],
            "ear.left": [("z", -flap * ease(t, 0.62, 0.45))],
            "ear.right": [("z", flap)],
            "tail": [("x", k(0, -6, -14, -20, -16, -8, -12, -4, 0, 0, 0, late=0.03)), ("y", k(0, 0, 3, 8, 12, 14, 10, -6, -4, -4, -4, late=0.03))],
            "howdah": [("y", k(0, 0, 0.3, 1, 1.8, 2.2, 1.5, -1.2, -0.4, -0.6, -0.6, late=0.02))],
        }
        feet = {}
        for name in LEGS:
            left, fore = "left" in name, "fore" in name
            # The weight stays on the left feet until it is past them.
            loose = ease(t, 0.28, 0.58) if left else ease(t, 0.24 if fore else 0.28, 0.5)
            if left:
                place = np.array([-0.4 * ease(t, 0.5, 0.62), -2.0 if fore else 1.0, k(0, 0, 0, 2.5, 4.8, 5.6, 5.0, 3.4, 3.2, 3.2, 3.2)])
            else:
                place = np.array([k(0, 0, 0, 0, 0, -1.0, -1.5, -0.5, 2.4, 2.0, 2.2), -1.5 if fore else 1.0, k(0, 0, 0, 3.5, 5.0, 4.0, 2.6, 1.4, 2.6, 2.4, 2.4)])
            feet[name] = ((0, 0, 0), loose * ((26 if fore else -14) if left else (14 if fore else -10)), sole(name, body, turn, loose, place))
        men = {
            "mahout": {
                "lean": [("y", k(0, 0, 1, 6, 16, 25, 20, 4, -13, -10, -11)), ("x", k(0, 0, -4, 3, 13, 10, 4, 6, 10, 9, 9))],
                "head": [("y", k(0, 0, 0, 3, 9, 14, 14, 6, -14, -10, -11)), ("x", k(0, 2, -4, -6, 4, 6, 2, -4, 6, 5, 5))],
                "hand": [("x", k(0, 0, -6, -16, -28, -34, -30, -12, -4, -6, -6)), ("y", k(0, 0, 0, 3, 8, 10, 6, 0, 0, 0, 0))],
            },
            "warrior": {
                "lean": [("y", k(0, 0, 0, 4, 14, 25, 26, 14, -9, -8, -8)), ("x", k(0, 0, -2, -4, 6, 9, 5, 2, 5, 4, 4))],
                "head": [("y", k(0, 0, 0, 2, 7, 13, 16, 12, -12, -9, -10)), ("x", k(0, 0, -2, -4, 0, 5, 3, 0, 5, 4, 4))],
                "hand": [("x", k(0, 0, 1, 3, 8, 13, 14, 10, 4, 5, 5))],
            },
        }
        # The driver's palm keeps its place on the elephant's brow until the roll pulls it off.
        rest = ARMS["mahout"]["left"]["hand"]
        chest = hung(body, body_point("mahout", WAIST), men["mahout"]["lean"])
        brow = np.linalg.solve(chest, np.r_[at(hung(body, JOINTS["head"], head), rest), 1])[:3] - rest
        off = ease(t, 0.3, 0.46)
        men["mahout"]["free"] = (1 - off) * brow + off * np.array([1.6, 1.0, 2.6]) * k(0, 0, 0, 0.4, 0.9, 1, 1, 0.8, 0.1, 0.2, 0.2)
        rows.append(rows_of(men, animal, feet))
    return np.array(rows)


# When each foot leaves the ground, as a share of the round: a hind foot, then the fore foot of the same side. An elephant keeps this
# order at every speed and never trots (Hutchinson and others 2006, https://doi.org/10.1242/jeb.02443); its fore feet are down longer.
ORDER = {"hind.left": 0.04, "fore.left": 0.29, "hind.right": 0.54, "fore.right": 0.79}
SWING = {"hind": 0.29, "fore": 0.25}


def march(count):
    """A slow walk. The stone travels, so a foot that bears weight keeps its place on it; the one in the air folds, reaches and is set
    down. The weight goes over to the side that carries it, and the men ride with it."""
    rows = []
    for t in np.arange(count) / count:
        feet = {}
        for name, start in ORDER.items():
            s = (t - start) % 1 / SWING[name[:4]]
            if s < 1:
                lift = np.sin(np.pi * s**0.85) ** 1.5
                ahead = np.interp(s, [0, 0.3, 0.72, 1], [0, -1.5, 1.4, 0]) * ease(s, 0, 0.12) * ease(s, 1, 0.86)
                hind = name.startswith("hind")
                feet[name] = ((0, ahead, (2.5 if hind else 2.9) * lift), (17 if hind else 24) * np.sin(2 * np.pi * min(s * 0.95, 1)) * lift, None)
        # Two sways a round would be a trot's; the weight goes from one side to the other once.
        side = -np.sin(2 * np.pi * (t - 0.06))  # to its right while the left feet are up
        nod = np.cos(4 * np.pi * (t - 0.30))
        body = hung(np.eye(4), np.array([0, -7.0, 10.0]), [("y", -1.7 * side), ("z", 1.1 * wave(t, 1, 0.12)), ("x", 0.5 * nod)], (0.55 * side, 0, 0.16 * nod - 0.2))
        lag = lambda late: wave(t, 1, late)  # noqa: E731, B023
        animal = {
            "body": body,
            "head": [("x", 2.6 * np.cos(4 * np.pi * (t - 0.36))), ("z", -1.6 * lag(0.12)), ("y", 0.9 * side)],
            "ear.left": [("z", -3 - 3 * np.cos(4 * np.pi * (t - 0.42)))],
            "ear.right": [("z", 3 + 3 * np.cos(4 * np.pi * (t - 0.42)))],
            "trunk.base": [("x", 2.5 * np.cos(4 * np.pi * (t - 0.41))), ("z", 4 * lag(0.2))],
            "trunk.middle": [("x", 3.5 * np.cos(4 * np.pi * (t - 0.46))), ("z", 5 * lag(0.27))],
            "trunk.tip": [("x", 5 * np.cos(4 * np.pi * (t - 0.51))), ("z", 6 * lag(0.34))],
            "tail": [("y", 9 * lag(0.3))],
            "howdah": [("y", 0.8 * lag(0.1))],
        }
        men = {
            "mahout": {"lean": [("y", 2.6 * side), ("x", 1.6 * np.cos(4 * np.pi * (t - 0.38))), ("z", 2 * lag(0.1))], "head": [("y", -1.6 * side), ("x", -1.5 * np.cos(4 * np.pi * (t - 0.42)))], "hand": [("x", 4 * lag(0.3))]},
            "warrior": {"lean": [("y", 2.9 * np.sin(-2 * np.pi * (t - 0.11))), ("x", 1.8 * np.cos(4 * np.pi * (t - 0.42)))], "head": [("y", -1.8 * side), ("z", 5 * lag(0.4))], "hand": [("x", -1.2 * lag(0.3))]},
        }
        rows.append(rows_of(men, animal, feet))
    return np.array(rows)


def idle(count, rest=None):
    """It fans its ears twice and lets them hang, feels about with its trunk, nods a little and swings its tail; its feet stay where
    they are. The driver breathes, looks round and lifts the goad a little; the soldier looks the other way with his hand on the rail."""
    standing, arms = None, ARMS
    if rest is not None and np.any(rest != np.eye(3, 4)):
        standing = dict(zip(BONES, rest))
        arms = {}
        for who, pair in ARMS.items():
            arms[who] = {}
            for side, arm_data in pair.items():
                bones = [standing[f"{who}.{side}.{part}"] for part in ("upper", "fore", "hand")]
                joints = np.stack([at(m, p) for m, p in zip(bones, arm_data["joints"])])
                shoulder, elbow, wrist = joints
                axis = unit(wrist - shoulder)
                # Keep the original pole's angle to the arm as the elbow changes sides.
                old = arm_data["joints"]
                along = unit(old[2] - old[0])
                pole = arm_data["pole"]
                parallel = along @ pole
                side_axis = unit(elbow - shoulder - axis * (axis @ (elbow - shoulder)))
                pole = axis * parallel + side_axis * np.linalg.norm(pole - along * parallel)
                arms[who][side] = dict(joints=joints, hand=at(bones[2], arm_data["hand"]), pole=pole)
    rows = []
    for t in np.arange(count) / count:
        animal = {
            "head": [("x", 1.4 * wave(t)), ("z", 1.7 * wave(t, 1, 0.2))],
            "ear.left": [("z", -9 * beats(t))],
            "ear.right": [("z", 9 * beats(t - 0.02))],
            "trunk.base": [("x", 3 * wave(t, 2, 0.1)), ("z", 5 * wave(t, 1, 0.3))],
            "trunk.middle": [("x", 4 * wave(t, 2, 0.2)), ("z", 6 * wave(t, 1, 0.37))],
            "trunk.tip": [("x", 7 * wave(t, 2, 0.3)), ("z", 6 * wave(t, 1, 0.44))],
            "tail": [("y", 7 * wave(t, 2) + 4 * wave(t, 3, 0.1))],
        }
        men = {
            "mahout": {
                "lean": [("x", 1.6 * wave(t, 2, 0.1)), ("y", 1.8 * wave(t, 1, 0.3)), ("z", 3 * wave(t, 1, 0.6))],
                "head": [("z", 14 * wave(t, 1, 0.66)), ("x", 3 * wave(t, 2, 0.25))],
                "hand": [("x", 7 * wave(t, 1, 0.1))],
            },
            "warrior": {
                "lean": [("x", 1.4 * wave(t, 2, 0.45)), ("y", -1.5 * wave(t, 1, 0.15)), ("z", 3 * wave(t, 1, 0.1))],
                "head": [("z", 17 * wave(t, 1, 0.15)), ("x", 2.5 * wave(t, 2, 0.5))],
                "hand": [("x", -2 * wave(t, 1, 0.1)), ("y", 1.0 * wave(t, 1, 0.3))],
            },
        }
        rows.append(rows_of(men, animal, standing=standing, arms=arms))
    return np.array(rows)
