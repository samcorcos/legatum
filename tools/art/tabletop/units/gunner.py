"""The Field Cannon's gunner: his new stance, his grip on the rammer, his drill at the shot, and his end. `guns.py` calls `cannon`.

The figure and its paint are those of the first pack, read from Git (`guns.SOURCE`). What is new: the left hand, which was a flat palm,
is the right one mirrored, so both close round the rammer; fringed epaulettes; and every movement, made here from key poses. A pose says
where his hips, chest, head, feet and rammer are. Arms and legs follow from that, each bent at its own joint.

He is posed in the measures of the first pack, then made smaller (`SMALL`) to match the gun and set down beside its trail (`STANDS`)."""
import json
import math
import sys
from io import BytesIO

import numpy as np
from PIL import Image

import guns as G
from guns import T, ease, stone
sys.path.insert(0, str(G.HERE.parent))
import idle  # noqa: E402

SHEET = (1024, 1024)
KIT = (0, 384)  # where the gun's own part of the sheet starts
# The gunner's parts of the old sheet, one for each copy, and where they lie on this one: left, top, side.
MOVED = (((1024, 0, 1024), (0, 0), 384), ((0, 1024, 768), (384, 0), 384), ((1536, 1024, 256), (768, 0), 256))
SMALL = 0.79
FROM, STANDS = np.array([-8.4, -8.0, G.STONE]), np.array([-9.6, -7.6, G.STONE])
LONGER = 1.12  # the rammer reaches down the whole bore
B = {b: i + 2 if i else 0 for i, b in enumerate(idle.BONES)}
SHAFT, HANDS = 21, {"r": 17, "l": 11}
X, Y, Z = np.eye(3)
unit = (lambda v: np.asarray(v, float) / np.linalg.norm(v))
turned = (lambda x, y, z: idle.turned(np.radians([x, y, z])))


NECK = np.array([-7.0, -5.65, 25.6])
LIFT = 12  # degrees his chin comes up


def pieces(p, f):
    """Which corners hang together: each gets the lowest number in its piece."""
    _, at = np.unique(np.round(p, 3), axis=0, return_inverse=True)
    at = at.reshape(-1)
    own, f = np.arange(at.max() + 1), at[f]
    while True:
        new = own.copy()
        for k in range(3):
            np.minimum.at(new, f[:, k], own[f].min(1))
        if (new == own).all():
            return own[at]
        own = new


def chin_up(v, share, f):
    """His head bent back at the neck, so his face shows under the shako. The shako sits higher and its peak is shorter."""
    p, n = v["p"].astype(float), v["n"][:, :3] / 127.0
    head, piece = share > 0.5, pieces(p, f)
    hat = head & (piece == piece[np.where(head, p[:, 2], -1).argmax()])
    ahead = NECK[0] - p[:, 0]  # he faces -x
    peak = hat & (p[:, 2] < 29.4) & (ahead > 2.1)
    p[peak, 0] = NECK[0] - 2.1 - (ahead[peak] - 2.1) * 0.45
    p[hat] += [0.45, 0, 0.5]
    t = np.clip((p[:, 2] - 25.2) / 1.2, 0, 1)
    a = np.radians(LIFT) * share * t * t * (3 - 2 * t)
    c, s = np.cos(a), np.sin(a)
    for q, mid in ((p, NECK), (n, np.zeros(3))):
        x, z = q[:, 0] - mid[0], q[:, 2] - mid[2]
        q[:, 0], q[:, 2] = c * x + s * z + mid[0], c * z - s * x + mid[2]
    moved = a > 0
    v["p"][moved], v["n"][moved, :3] = p[moved], np.round(n[moved] * 127)


class Figure:
    """The first pack's gunner, his joints, and the frame of his right hand on the shaft."""

    def __init__(self):
        self.listed = json.loads(G.source("gun", "manifest.json"))
        self.v = np.frombuffer(G.source("gun", "mesh.v"), T.CORNER).copy()
        self.f = np.frombuffer(G.source("gun", "mesh.i"), "<u2")
        self.hold = np.frombuffer(G.source("gun", "skin.v"), T.HOLD).copy()
        poses = np.frombuffer(G.source("gun", "poses.f32"), "<f4").reshape(-1, 22, 3, 4).astype(float)
        moving = np.concatenate([poses[c["first"]:c["first"] + c["count"]] for n, c in self.listed["clips"].items() if n != "fall"])
        self.J = idle.joints(moving[:, [0, *range(3, 21)]])
        a, n = self.levels[0]["corners"]
        p = self.v["p"][a:a + n][(self.hold["b"][a:a + n, 0] == SHAFT)].astype(float)
        self.along = np.linalg.svd(p - p.mean(0), full_matrices=False)[2][0]
        if self.along[2] < 0:
            self.along = -self.along
        reach = p @ self.along
        self.foot = p[reach < reach.min() + 0.5].mean(0)
        self.long = np.ptp(reach)
        wrist = self.J["hand_r"]
        self.grip = self.foot + self.along * ((wrist - self.foot) @ self.along)
        self.away = unit(wrist - self.grip)
        self.frame = np.stack([self.along, self.away, np.cross(self.along, self.away)], 1)
        self.off = np.linalg.norm(wrist - self.grip)
        self.set = {}  # how each hand is turned about the shaft at rest

    @property
    def levels(self):
        return self.listed["models"]["gun"]["levels"]

    def over(self, s, toe):
        """How far up a foot goes, tipped by `toe` degrees, for its sole just to touch the stone."""
        joint = self.J[f"foot_{s}"]
        return G.STONE + 0.01 - joint[2] - ((self.soles[s] - joint) @ turned(toe, 0, 0).T)[:, 2].min()

    def limb(self, names, start, goal, pole):
        """Two bones from `start` to `goal`, their middle joint towards `pole`. Each keeps its side to the plane it bends in."""
        a, b, c = (self.J[n] for n in names)
        one, two = np.linalg.norm(b - a), np.linalg.norm(c - b)
        far = np.linalg.norm(goal - start)
        if far > (one + two) * 0.998:
            goal, far = start + (goal - start) / far * (one + two) * 0.998, (one + two) * 0.998
        along = (goal - start) / far
        x = (one ** 2 - two ** 2 + far ** 2) / (2 * far)
        side = pole - along * (along @ pole)
        knee = start + along * x + unit(side) * math.sqrt(max(one ** 2 - x ** 2, 0))
        was, now = np.cross(b - a, c - b), np.cross(knee - start, goal - knee)

        def frame(d, n):
            d, n = unit(d), unit(n)
            return np.stack([d, n, np.cross(d, n)], 1)
        out = [idle.about(frame(q - p, now) @ frame(j - i, was).T, i, p) for i, j, p, q in ((a, b, start, knee), (b, c, knee, goal))]
        return out, knee, goal

    def pose(self, k):
        """One row for the bones 3 to 21, in the measures of the first pack."""
        J, m = self.J, {}
        hips = turned(*k["hips"])
        m["pelvis"] = idle.about(hips, J["pelvis"], J["pelvis"] + k["at"])
        on, turn = "pelvis", hips
        for name, share in (("spine_01", 0.35), ("spine_02", 0.35), ("spine_03", 0.30)):
            turn = turned(*(np.array(k["chest"]) * share)) @ turn
            m[name] = idle.about(turn, J[name], idle.at(m[on], J[name]))
            on = name
        for name, share in (("neck_01", 0.45), ("Head", 0.55)):
            turn = turned(*(np.array(k["head"]) * share)) @ turn
            m[name] = idle.about(turn, J[name], idle.at(m[on], J[name]))
            on = name
        for s in "lr":
            foot = J[f"foot_{s}"] + k[f"foot_{s}"][:3]
            m[f"foot_{s}"] = idle.about(turned(*k[f"foot_{s}"][3:]), J[f"foot_{s}"], foot)
            names = [f"{b}_{s}" for b in ("thigh", "calf", "foot")]
            (m[names[0]], m[names[1]]), _, end = self.limb(names, idle.at(m["pelvis"], J[names[0]]), foot, np.array(k["knees"]))
            m[names[2]][:, 3] += end - foot
        # The rammer goes with the chest or by itself, and the hands go with the rammer unless they let go.
        chest = m["spine_03"]
        along, at = unit(k["shaft"]), np.array(k["grip"], float)
        side = unit(self.away - along * (along @ self.away))
        rows = np.tile(np.eye(3, 4), (24, 1, 1))
        rows[SHAFT] = idle.about(np.stack([along, side, np.cross(along, side)], 1) @ self.frame.T, self.grip, at)
        for s, up in (("r", 0.0), ("l", -k["apart"])):
            names = [f"{b}_{s}" for b in ("upperarm", "lowerarm", "hand")]
            start, hold = idle.at(chest, J[names[0]]), at + along * up
            pole = chest[:, :3] @ np.array(k[f"elbow_{s}"], float)
            free = k["free_" + s]
            elbow = start
            local = np.stack([along, rows[SHAFT, :, :3] @ self.away, rows[SHAFT, :, :3] @ self.frame[:, 2]], 1)
            for _ in range(4):  # the hand turns about the shaft until its wrist points at the elbow
                side = elbow - hold
                side = unit(side - along * (along @ side))
                if k.get("firm"):
                    side = local @ self.set[s]
                wrist, held = hold + side * self.off, along
                if free is not None:  # an open grip follows the arm
                    wrist = wrist * (1 - free[0]) + np.array(free[1:4]) * free[0]
                    side = unit(side * (1 - free[0]) + unit(elbow - wrist) * free[0])
                    held = unit(along - side * (side @ along))
                (m[names[0]], m[names[1]]), elbow, end = self.limb(names, start, wrist, pole)
            self.set.setdefault(s, local.T @ side)
            hand = np.stack([held, side, np.cross(held, side)], 1) @ self.frame.T
            m[names[2]] = idle.about(hand, self.grip + self.away * self.off, end)
        for b, row in m.items():
            rows[B[b]] = row
        return rows


# The stance of his attack, in which his mesh is stored too. How he rests is in `rests/gunner.py`.
# He stands with his left foot forward, both hands on the upright rammer, and looks over the gun at the enemy.
REST = dict(at=(0.2, 1.2, -0.45), hips=(0, 0, -4), chest=(2, -1, -4), head=(-3, 0, -52), foot_l=(0, 0, 0, 0, 0, 0), foot_r=(0.2, 2.6, 0, 0, 0, 0),
            knees=(-0.35, 1, 0), grip=(-9.7, -1.7, 20.0), shaft=(-0.34, 0.12, 1), apart=4.3, elbow_r=(-0.75, -0.45, -0.7), elbow_l=(0.8, -0.2, -0.75),
            free_l=None, free_r=None)


def blend(a, b, t):
    out = {}
    for k in a:
        p, q = a[k], b[k]
        if p is None and q is None:
            out[k] = None
        elif k.startswith("free"):
            p, q = (np.array(v if v is not None else (0, *w[1:]), float) for v, w in ((p, q), (q, p)))
            out[k] = p * (1 - t) + q * t
        else:
            out[k] = np.asarray(p, float) * (1 - t) + np.asarray(q, float) * t
    return out


def played(keys, t):
    """The pose at `t`, from (share, changes from REST) in order."""
    for (a, p), (b, q) in zip(keys[:-1], keys[1:]):
        if t <= b:
            return blend(REST | p, REST | q, ease((t - a) / (b - a)))
    return REST | keys[-1][1]


# At the shot: he leans out clear of the wheel and turns his face from the vent, takes the blast, straightens, and brings the sponge down
# towards the muzzle, ready for the next round.
CLEAR = dict(at=(-1.7, 0.4, -1.5), hips=(2, -5, 5), chest=(10, -9, 10), head=(10, -4, 6), grip=(-15.3, -3.3, 20.6), shaft=(-0.33, -0.35, 1), elbow_l=(-0.3, 1, -0.4))
BLAST = dict(at=(-2.3, -0.2, -1.9), hips=(1, -7, 8), chest=(14, -13, 14), head=(16, -6, 12), grip=(-16.3, -3.8, 20.2), shaft=(-0.33, -0.38, 1), elbow_l=(-0.3, 1, -0.4))
UP = dict(at=(-0.6, 0.8, -0.7), hips=(0, -2, 0), chest=(2, -3, 0), head=(-4, 0, -44), grip=(-9.8, -1.9, 19.9), shaft=(-0.40, 0.22, 1))
READY = dict(at=(0.5, 1.9, -1.1), hips=(-2, 1, -8), chest=(-7, 2, -10), head=(2, 0, -44), grip=(-9.0, -0.4, 18.4), shaft=(-0.22, 0.80, 0.70))
DRILL = [(0, {}), (0.12, dict(REST, at=(0.4, 1.3, -0.5), head=(-3, 0, -56))), (0.28, CLEAR), (0.35, CLEAR), (0.42, BLAST), (0.50, BLAST), (0.68, UP), (0.84, READY), (1, {})]


OUT = 3.8  # how far he keeps from the gun as he pushes it, so that it hides less of him from the far side
TRAIL = 3  # degrees the carriage tips about its axle as it rolls, so that the end of its trail clears the stone
LIFTS = 2 / 24  # where in the round his left foot leaves the stone, two rows in


def packed(x, y, z):
    """A place on the gun, in the measures he is posed in."""
    return (np.array([x, y, z], float) - STANDS) / SMALL + FROM


# How he stands to it: his hips (y, z), how far they and his chest bend (forward, round), how high on the wheel his hands lie (degrees above
# its hub), how much nearer the gun than `OUT` his hips and his feet are, how far under him his feet come and how long he steps.
# His feet are as far in as they are so that the piece can grow by a quarter on its stone with more than half of each planted boot inside the edge.
PUSH = dict(y=2.82, z=-0.89, hips=(-28.0, -7.93), chest=(0, -24.94), hands=28.4, x=0.92, feet=2.5, under=3.91, reach=4.37)


def marching(t, fig, tip, rim):
    """On the march he leans on the wheel and pushes, both hands high on its rim and the rammer laid on the trail, which `tip` holds off the stone. `rim` says
    where his hands lie. Two long steps a hex: the feet
    drive back under him in turn, so `gait` in the manifest says they pass. The one that bears him lies flat on the stone."""
    row, push = {}, PUSH
    reach = push["reach"]
    for s, start, x in (("l", LIFTS, -6.4), ("r", LIFTS + 0.5, -9.2)):
        u = (t - start) % 1 * 2
        w = min(u, 1)  # through the air, and then back over the stone
        y = -reach + 2 * reach * ease(w) if u < 1 else reach - 2 * reach * (u - 1)
        # The heel comes up first and lands first.
        toe = -24 * math.sin(math.pi * min(w / 0.55, 1)) + 14 * math.sin(math.pi * max((w - 0.5) / 0.5, 0))
        joint = fig.J[f"foot_{s}"]
        row[f"foot_{s}"] = (x - OUT + push["feet"] - joint[0], y - 8.2 + push["under"] - joint[1], fig.over(s, toe) + 2.4 * math.sin(math.pi * w) ** 2, toe, 0, 0)
    a, b = math.sin(math.tau * t), math.cos(2 * math.tau * t)
    rammer = tip[:, :3] @ (2.6, -3.5, 11.6) + tip[:, 3]
    return REST | row | dict(at=np.array([0.3 * a - OUT + push["x"], 0.4 * b + push["y"], 0.6 * b + push["z"]]), hips=(push["hips"][0], 0, push["hips"][1] + 5 * a),
                             chest=(push["chest"][0] - 3 * b, 0, push["chest"][1] - 6 * a), head=(24, 0, 10),
                             grip=packed(*rammer), shaft=tip[:, :3] @ (0.07, 1, 0.3), knees=(0, 1, 0.1), elbow_l=(0.6, -0.6, -0.5), elbow_r=(-0.8, -0.5, -0.4),
                             free_l=(1, *packed(-6.6, *rim)), free_r=(1, *packed(-10.2, *rim)))


def standing(t):
    """Two breaths and one shift of the weight. He looks along the gun, then out to his right."""
    w = (lambda n, late=0.0: math.sin(math.tau * (n * t - late)))
    look = ease((t - 0.30) / 0.14) * (1 - ease((t - 0.66) / 0.14))
    breath = w(2)
    at = np.array(REST["at"]) + [0.28 * w(1), 0.10 * w(1, 0.1), -0.06 * abs(w(1))]
    return REST | dict(firm=True, at=at, hips=(0, 1.0 * w(1), -4), chest=(2 - 1.0 * breath, -1 - 0.8 * w(1), -4 + 2.0 * w(1, 0.15) + 3 * look),
                       head=(-3 + 1.0 * breath, 0, -52 + 48 * look), grip=np.array(REST["grip"]) + [0.20 * w(1), 0.12 * breath, 0.10 * breath],
                       shaft=(-0.34 + 0.012 * w(1, 0.2), 0.10 + 0.010 * breath, 1))


# He reels, drops to his knees and folds over beside the trail. The rammer falls lengthwise outside him.
STRUCK = dict(at=(-0.6, -1.0, -0.9), hips=(9, -2, 4), chest=(16, -6, 10), head=(14, 0, -10), grip=(-10.0, -1.4, 20.5), shaft=(-0.45, 0.25, 1),
              free_l=(1, -3.2, -2.6, 23.5))
BUCKLED = dict(at=(-1.5, -2.1, -5.0), hips=(12, -5, 6), chest=(-15, -8, 8), head=(-18, 0, 4), grip=(-15.0, -1.5, 15.0), shaft=(-0.5, 0.8, 0.7),
               free_l=(1, -4.4, -4.2, 15.0), free_r=(0.5, -14.5, -5.0, 15.5))
KNEEL = dict(at=(-1.5, -2.8, -6.0), knees=(1, 0.5, 0.9), hips=(4, -6, 4), chest=(-35, 3, 5), head=(-16, 0, 4), grip=(-17.0, -0.8, 7.0), shaft=(0.02, 1.0, 0.18),
             foot_l=(-0.4, -1.2, 1.65, -32, 0, -6), foot_r=(-0.8, 0.8, 0.5, -30, 0, 14), free_l=(1, -4.6, -1.4, 7.0), free_r=(1, -15.6, -4, 6.5))
DOWN = dict(at=(-2.45, -2.4, -8.8), hips=(-77, -8, 6), chest=(-14, -3, 27), head=(0, 0, -12), grip=(-16.5, 2.1, 4.0), shaft=(-0.17, 1, 0),
            foot_l=(0, -8, 1.8, -70, 0, -6), foot_r=(1, -2.8, -0.1, -80, 0, 14), knees=(1, 0.2, 0.28),
            free_l=(1, -5.7, -0.4, 5.1), free_r=(1, -15, -2.8, 5.4), elbow_l=(0.8, -0.3, -0.1))
for fallen in (BUCKLED, KNEEL):
    fallen["elbow_l"] = (0.8, -0.5, 0)
END = [(0, {}), (0.13, STRUCK), (0.29, BUCKLED), (0.4, KNEEL), (0.68, DOWN), (1, DOWN)]


def hands(fig, v, hold, f):
    """The left hand, closed: the right one mirrored in the plane of its shaft and its wrist. The flat one goes."""
    share = [((hold["b"] == b) * (hold["s"] / 255.0)).sum(1) for b in (11, 17)]
    own, other = share
    f = f[~(own[f] > 0.5).any(1)]
    # What is left of the wrist goes with the forearm, inside the cuff.
    at = hold["b"] == 11
    hold["b"][at] = 10
    mine = f[(other[f] > 0.35).all(1)]
    used, back = np.unique(mine, return_inverse=True)
    new, held = v[used].copy(), hold[used].copy()
    side = fig.frame[:, 2]
    p = new["p"].astype(float)
    new["p"] = p - 2 * np.outer((p - fig.grip) @ side, side)
    n = new["n"][:, :3] / 127.0
    new["n"][:, :3] = np.round((n - 2 * np.outer(n @ side, side)) * 127)
    held["b"][:], held["s"][:] = 0, 0
    held["b"][:, 0], held["s"][:, 0] = 11, 255
    return np.concatenate([v, new]), np.concatenate([hold, held]), np.concatenate([f, back.reshape(-1, 3)[:, ::-1] + len(v)])


def epaulettes(fig, v, hold, f, fine, red):
    """A fringed cap on each shoulder, the mark of the foot gunners. `red` is where the sheet has plain red."""
    s = T.Solid()
    rings = [(1.4, -0.85), (1.8, -0.9), (1.5, 0.05), (0.95, 0.40), (0, 0.52)] if fine else [(1.8, -0.9), (1.45, 0.1), (0, 0.5)]
    cap = T.lathe(rings, 10 if fine else 6, uv=lambda p: np.tile(np.asarray(red, float), (len(p), 1)), crease=50)
    for side in "lr":
        a, b = fig.J[f"upperarm_{side}"], fig.J["spine_03"]
        way = unit((a - b) * [1, 1, 0])
        up = unit(Z + 0.42 * way)
        flat = unit(way - up * (way @ up))
        s.take(cap, np.stack([flat, np.cross(up, flat), up], 1), a + way * 0.35 + Z * 1.45)
    p, uv, n, gloss = s.all()
    new = np.zeros(len(p) * 3, T.CORNER)
    new["p"], new["n"][:, :3] = p.reshape(-1, 3), np.round(n.reshape(-1, 3) * 127)
    new["uv"] = np.round(uv.reshape(-1, 2) / (2048, 1792) * 65535)
    new, back = np.unique(new, return_inverse=True)
    held = np.zeros(len(new), T.HOLD)
    held["b"][:, 0], held["s"][:, 0] = B["spine_03"], 255
    return np.concatenate([v, new]), np.concatenate([hold, held]), np.concatenate([f, back.reshape(-1, 3)[:, ::-1] + len(v)])


def plain_red(sheet, box):
    """The middle of the evenest red patch in a part of the sheet."""
    x, y, side = box
    n = max(side // 85, 4)
    c = np.asarray(sheet.crop((x, y, x + side, y + side)), float)
    c = c[:side // n * n, :side // n * n].reshape(side // n, n, side // n, n, 3)
    mean, rough = c.mean((1, 3)), c.std((1, 3)).sum(-1)
    fit = rough + 1e3 * ((mean[..., 0] < 150) | (mean[..., 1] > 75) | (mean[..., 2] > 75))
    row, col = np.unravel_index(fit.argmin(), fit.shape)
    return x + (col + 0.5) * n, y + (row + 0.5) * n


def longer(fig, v, hold):
    on = hold["b"][:, 0] == SHAFT
    p = v["p"][on].astype(float)
    # Move the shaft through his grip so that its lower end clears the stone.
    v["p"][on] = p + np.outer((p - fig.grip) @ fig.along * (LONGER - 1) + 4.75, fig.along)


def skinned(rows, v, hold):
    """The corners as a row of poses has them."""
    share = hold["s"] / 255.0
    m = np.einsum("ij,ijkl->ikl", share, rows[hold["b"]])
    v["p"] = np.einsum("ikl,il->ik", m[:, :, :3], v["p"].astype(float)) + m[:, :, 3]
    n = np.einsum("ikl,il->ik", m[:, :, :3], v["n"][:, :3] / 127.0)
    v["n"][:, :3] = np.round(n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-6) * 127)


def whole(m):
    return np.concatenate([m, np.tile([[[0, 0, 0, 1.0]]], (len(m), 1, 1))], 1)


def soldier(fig, k, rest, old):
    (a, n), (b, m) = fig.levels[k]["corners"], fig.levels[k]["indices"]
    v, hold, f = fig.v[a:a + n].copy(), fig.hold[a:a + n].copy(), fig.f[b:b + m].reshape(-1, 3).astype(int)
    f = f[(hold["b"][f, 0] >= 3).all(1)]
    used = np.unique(f)
    v, hold, f = v[used], hold[used], np.searchsorted(used, f)
    chin_up(v, ((hold["b"] == 8) * (hold["s"] / 255.0)).sum(1), f)
    longer(fig, v, hold)
    v, hold, f = hands(fig, v, hold, f)
    if k < 2:
        v, hold, f = epaulettes(fig, v, hold, f, k == 0, plain_red(old, MOVED[k][0]))
    skinned(rest, v, hold)
    v["p"] = (v["p"] - FROM) * SMALL + STANDS
    (x, y, side), to, size = MOVED[k]
    was = v["uv"] / 65535 * (2048, 1792)
    assert ((was > np.array([x, y]) - 1) & (was < np.array([x, y]) + side + 1)).all()
    v["uv"] = np.round(((was - (x, y)) * size / side + to) / SHEET * 65535)
    # The uniform, boots and trousers are separate shells. Keep each whole, including the corners shared by two bones.
    part = pieces(v["p"], f)
    detail = np.isin(hold["b"][:, 0], [7, 8, 9, 10, 11, 15, 16, 17, SHAFT])
    keep = np.isin(part[f[:, 0]], part[detail])
    return v, hold, f, keep


def level(fig, k, g, men):
    """Keep the face, arms, hands and rammer. Borrow the uniform and legs from the next copy down."""
    vs, hs, fs = [], [], []
    for copy, detail in ((k, True), (min(k + 1, 2), False)):
        v, hold, f, keep = men[copy]
        faces = f[keep == detail]
        used = np.unique(faces)
        fs.append(np.searchsorted(used, faces) + sum(map(len, vs)))
        vs.append(v[used])
        hs.append(hold[used])
    v, hold, f = map(np.concatenate, (vs, hs, fs))
    bottom, faces = stone(fig.listed, "gun", k)
    bottom["uv"] = np.round((bottom["uv"] / 65535 * (2048, 1792) - (1280, 1280) + (768, KIT[1])) / SHEET * 65535)
    base, order = np.concatenate([bottom, v]), np.concatenate([faces, f + len(bottom)])
    out, tris, held = G.level(base, order, g, SHEET, KIT)
    held[len(bottom):len(base)] = hold
    return out, tris, held


def moved(rows, back):
    """Rows of his bones, for corners that already stand as at rest and at the gun's scale."""
    big, small = np.eye(4), np.eye(4)
    big[:3] = np.column_stack([np.eye(3) / SMALL, FROM - STANDS / SMALL])
    small[:3] = np.column_stack([np.eye(3) * SMALL, STANDS - FROM * SMALL])
    return (small @ whole(rows) @ back @ big)[:, :3]


MARCH, STRIKE, FALL, IDLE = 24, 41, 45, 14
SHIFT = 0.27  # metres the gun runs back


def runs(t):
    """How far back the gun has run, `t` counted from the shot: thrown back at once, slowed by its trail, still, then run up again."""
    if t <= 0:
        return 0.0
    if t < 0.17:
        return 1 - (1 - t / 0.17) ** 2.2
    return 1 - ease((t - 0.30) / 0.33)


def broken_wheel(k, axle, r, tail, trunnion):
    """The linchpin breaks. The wheel rolls off the stone and topples as the bare axle comes down."""
    foot = np.array([0.76 * k, axle[1], G.STONE])
    edge = foot * [-1, 1, 1]
    line = foot - (tail - [0.30 * k, 0, 0])
    line /= np.linalg.norm(line)
    # Tip about the sound wheel and the trail until the broken end of the axle is just above the stone.
    tilt = math.degrees(math.asin((r - 0.13 * k) / (1.84 * k * line[1])))
    for i in range(FALL):
        t = i / (FALL - 1)
        up = 3.2 * math.sin(math.pi * min(t / 0.34, 1))
        down = ease((t - 0.16) / 0.30) - 0.10 * math.sin(math.pi * min(max((t - 0.46) / 0.16, 0), 1))
        roll = G.tipped(line, -tilt * down)
        body = G.after(np.column_stack([roll, foot - roll @ foot + [0, 0, 0.12 * down]]), G.about_x(up + 0.44 * down, tail))
        fall = ease((t - 0.20) / 0.36) ** 1.3 - 0.07 * math.sin(math.pi * min(max((t - 0.56) / 0.18, 0), 1))
        barrel = G.after(body, G.about_x(-(G.PARTS["gun"]["elevation"] + 6) * fall, trunnion))
        # As the rim clears the edge, the wheel drops to the grass. The long nave props it up on its side.
        go = 1 - (1 - min(max((t - 0.08) / 0.72, 0), 1)) ** 2
        lean = 90 * ease((t - 0.30) / 0.55) ** 1.4
        spin = G.about_x(-math.degrees(0.98 * k * go / r), axle)
        tip = T.turned(1, -lean)
        sine, cosine = -tip[0, 2], tip[2, 2]
        height = max(0.046 * k * sine, 0.245 * k * sine - 0.65 * k * cosine)
        drop = (G.STONE - 0.25) * ease((t - 0.52) / 0.19)
        away = np.array([-0.45 * k * go, 0.98 * k * go, height + 0.02 * go - drop])
        wheel = G.after(np.column_stack([tip, edge + away - tip @ edge]), spin)
        yield body, barrel, wheel


def cannon():
    fig = Figure()
    near, small = G.cannon(True), G.cannon(False)
    near.measure()
    rest = fig.pose(REST)
    back = np.linalg.inv(whole(rest))
    back[[0, 1, 2, 22, 23]] = np.eye(4)
    old = Image.open(BytesIO(G.source("gun", "paint.webp"))).convert("RGB")
    men = [soldier(fig, k, rest, old) for k in range(3)]
    parts = [level(fig, k, g, men) for k, g in enumerate((near, small, small))]
    ground = np.asarray(old.crop((1280, 1280, 1536, 1536)), float)
    sheet = Image.new("RGB", SHEET, (124, 116, 100))
    for (x, y, side), to, size in MOVED:
        sheet.paste(old.crop((x, y, x + side, y + side)).resize((size, size), Image.Resampling.LANCZOS), to)
    sheet.paste(Image.fromarray((G.paint("gun", ground, near, None) + 0.5).astype("u1")), KIT)
    out = BytesIO()
    sheet.save(out, "WEBP", quality=G.QUALITY["gun"], method=6)

    # His boots as they are drawn, back where the first pack has them.
    fig.soles = {}
    for s in "lr":
        b, off = B[f"foot_{s}"], REST[f"foot_{s}"][:3]
        own = np.concatenate([v["p"][(hold["b"][:, 0] == b) & (hold["s"][:, 0] > 240)] for v, _, hold in parts])
        fig.soles[s] = (own - STANDS) / SMALL + FROM - off

    k, ahead = G.PLACED["gun"]
    axle = near.placed((0, 0, near.sizes["wheel"][:, 2].max() / 2))
    r, tail = axle[2] - G.STONE, near.placed((0, -2.30, 0))
    trunnion, still = near.placed(near.trunnion), np.eye(3, 4)
    rows = [np.tile(still, (24, 1, 1))]

    def put(pose, body=still, wheels=(still, still), barrel=None):
        row = moved(fig.pose(pose), back)
        row[0], row[1], row[2], row[23] = still, body, *wheels
        row[22] = body if barrel is None else barrel
        rows.append(row)

    up = math.radians(PUSH["hands"])
    rim = axle[1] - r * math.cos(up), axle[2] + r * math.sin(up)
    for i in range(MARCH):
        t = i / MARCH
        jolt = -0.45 * (1 - math.cos(2 * math.tau * t)) - 0.2 * (1 - math.cos(3 * math.tau * t))
        tip = G.about_x(jolt - TRAIL, axle)
        put(marching(t, fig, tip, rim), tip)
    for i in range(STRIKE):
        t = i / (STRIKE - 1)
        far = -SHIFT * k * runs(t - G.HIT)
        hop = 0.3 * math.sin(math.pi * min(max((t - G.HIT) / 0.11, 0), 1))
        go = G.shift((0, far, 0))
        body = G.after(go, G.about_x(hop, tail))
        wheel = G.after(body, G.about_x(-math.degrees(far / r), axle))
        put(played(DRILL, t), body, (wheel, wheel))
    lost = broken_wheel(k, axle, r, tail, trunnion)
    for i, (body, barrel, right) in enumerate(lost):
        put(played(END, i / (FALL - 1)), body, (body, right), barrel)
    for i in range(IDLE):
        put(standing(i / IDLE))
        rows[-1][list(HANDS.values())] = rows[-1][SHAFT]
    listed = fig.listed
    listed["bones"] = 24
    listed["paint"]["size"] = list(SHEET)
    x = 0.76 * k
    y, z = axle[1:]
    listed["gait"] = {"cycles": 1.0, "passes": True, "feet": [{"bones": [14], "lift": round(LIFTS, 4), "swing": 0.5}, {"bones": [20], "lift": round(LIFTS + 0.5, 4), "swing": 0.5}],
                      "wheels": [{"bone": b, "axle": np.round([s * x, y, z], 3).tolist(), "radius": round(r, 3)} for b, s in ((2, 1), (23, -1))]}
    first, listed["clips"] = 1, {}
    for name, count, more in (("march", MARCH, dict(loop=True, seconds=0.8, stride=round(math.tau * r, 3))), ("strike", STRIKE, dict(hit=G.HIT, seconds=1.05)),
                              ("fall", FALL, dict(seconds=0.7)), ("idle", IDLE, dict(loop=True, seconds=7.0))):
        listed["clips"][name] = {"first": first, "count": count, **more}
        first += count
    poses = np.round(np.stack(rows), 5).astype("<f4")
    return parts, out.getvalue(), poses, listed
