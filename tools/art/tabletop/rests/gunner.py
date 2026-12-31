"""The Field Cannon's gunner at ease: he stands upright beside the trail with his rammer grounded, and bends to the gun only for the shot.

    python3 tools/art/tabletop/rests/gunner.py [--check] [PACK]     PACK: the folder of unit-gun, in assets/tabletop unless told

It changes the pack as it finds it, and a second run changes nothing. It writes his bones in row 0, in the idle, in the strike before and
after the blow, and in the first rows of the fall. The mesh, the gun, the march and the strike's rows from 28 to 45 percent stay as they
are. The poses are in the measures of `units/gunner.py`, which has his joints."""
import hashlib
import json
import math
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "units"), str(HERE.parent)]
import gunner as M  # noqa: E402
from guns import T, ease  # noqa: E402
from pack import include_rest  # noqa: E402

PACK = HERE / "../../../../assets/tabletop/unit-gun"
HIS = slice(3, 22)  # his bones and the rammer
KEPT = 0.28, 0.45  # the shares of the strike that stay as they are
X, Y = -9.6, -6.0  # where he stands: no farther out than his right boot in the blow, so that the piece can grow on its stone

# Upright on both feet, a little apart, the rammer's foot on the stone outside him and his right hand on its staff. His left arm hangs.
# A boot turned much further from how the march sets it down would shrink as the board blends the two.
# `down` is how far the staff has slid down through his hands; `grounded` finds it.
EASE = M.REST | dict(at=(X - M.FROM[0], Y + 6.5, 1.2), hips=(0, 0, -6), chest=(-5, 0, -2), head=(-4, 0, -20), knees=(-0.15, 1, 0),
                     foot_l=(X + 8.4, Y + 5.2, 0, 0, 0, 6), foot_r=(X + 8.4, Y + 11.1, 0, 0, 0, -20),
                     grip=(X - 4.4, Y + 2.2, 17.5), shaft=(-0.02, 0.06, 1), elbow_r=(-0.8, -0.6, -0.6), elbow_l=(0.4, -0.8, -0.3),
                     free_l=(1, X + 3.9, Y + 1.3, 13.6), down=0.0)


def step(a, b, u, sharp):
    """From one pose to another. Where a foot changes its place he lifts it: the left one first, then the right one. `sharp` is how much of
    the movement keeps one pace, for a man who is hit."""
    out = M.blend(a, b, ease(u) * (1 - sharp) + u * sharp)
    for s, late in (("l", 0.0), ("r", 0.4)):
        p, q = (np.array(k[f"foot_{s}"], float) for k in (a, b))
        t = min(max((u - late) / 0.6, 0), 1)
        far = min(np.linalg.norm((q - p)[:2]) / 2, 1)
        out[f"foot_{s}"] = p + (q - p) * ease(t) + np.array([0, 0, 1.3 * far * math.sin(math.pi * t) ** 2, 0, 0, 0])
    return out


def played(keys, t, sharp=0.0):
    for (a, p), (b, q) in zip(keys[:-1], keys[1:]):
        if t <= b:
            return step(p, q, (t - a) / (b - a), sharp)
    return keys[-1][1]


class Gunner:
    def __init__(self, corners, holds):
        self.fig = M.Figure()
        self.back = np.linalg.inv(M.whole(self.fig.pose(M.REST)))
        self.back[[0, 1, 2, 22, 23]] = np.eye(4)
        self.staff = corners["p"][(holds["b"][:, 0] == M.SHAFT) & (holds["s"][:, 0] == 255)].astype(float)
        self.fig.set = {}  # his hands close on the staff as they do at ease
        self.fig.pose(EASE)
        way = M.unit(EASE["shaft"])
        self.high = (EASE["grip"][2] - M.FROM[2]) / way[2]  # from the foot of the staff to his hand
        self.foot = np.array(EASE["grip"]) - way * self.high
        self.ease = self.grounded(EASE)

    def row(self, k):
        rows = self.fig.pose(k)
        rows[M.SHAFT, :, 3] -= M.unit(k["shaft"]) * k["down"]
        return np.round(M.moved(rows, self.back)[HIS], 6)  # with one digit less his hand seems to slip on the staff

    def low(self, rows):
        """How high the lowest point of the staff is."""
        m = rows[M.SHAFT - HIS.start]
        return (self.staff @ m[2, :3] + m[2, 3]).min()

    def grounded(self, k):
        """The same pose with the foot of the staff on the stone."""
        return k | dict(down=k["down"] + (self.low(self.row(k)) - M.G.STONE - 0.01) / M.SMALL / M.unit(k["shaft"])[2])

    def clear(self, k):
        """Its row. A staff that would dip into the stone stands on it."""
        row = self.row(k)
        return row if self.low(row) >= M.G.STONE else self.row(self.grounded(k))

    def standing(self, t):
        """Two breaths and one shift of the weight, as `units/gunner.py` has them. The staff only leans about its foot."""
        w = (lambda n, late=0.0: math.sin(math.tau * (n * t - late)))
        look = ease((t - 0.30) / 0.14) * (1 - ease((t - 0.66) / 0.14))
        breath, k = w(2), self.ease
        shift = np.array([0.28 * w(1), 0.10 * w(1, 0.1), -0.06 * abs(w(1))])
        way = M.unit(np.array(k["grip"]) + [0.20 * w(1), 0.12 * breath, 0] - self.foot)
        free = np.array(k["free_l"]) + [0, *(shift + [0, 0.10 * breath, 0.08 * breath])]
        return k | dict(firm=True, at=np.array(k["at"]) + shift, hips=(0, 1.0 * w(1), -6),
                        chest=(-5 - 1.0 * breath, -0.8 * w(1), -2 + 2.0 * w(1, 0.15) + 3 * look),
                        head=(-4 + 1.0 * breath, 0, -20 + 32 * look), grip=self.foot + way * self.high, shaft=way, free_l=free)


def made(files):
    """The pack's files with him at ease."""
    listed = json.loads(files["manifest.json"])
    poses = np.frombuffer(files["poses.f32"], "<f4").reshape(-1, listed["bones"], 3, 4).copy()
    him = Gunner(np.frombuffer(files["mesh.v"], T.CORNER), np.frombuffer(files["skin.v"], T.HOLD))
    clips = {n: poses[c["first"]:c["first"] + c["count"]] for n, c in listed["clips"].items()}
    flat = (lambda k: M.REST | dict(down=0.0) | k)
    drill = [(0, him.ease), (0.04, him.ease), (0.28, flat(M.CLEAR)), (0.35, flat(M.CLEAR)), (0.42, flat(M.BLAST)), (0.50, flat(M.BLAST)),
             (0.68, flat(M.UP)), (0.95, him.ease), (1, him.ease)]
    end = [(0, him.ease), *((t, flat(k)) for t, k in M.END[1:])]
    poses[0, HIS] = him.row(him.ease)
    for i, row in enumerate(clips["strike"]):
        t = i / (len(clips["strike"]) - 1)
        if not KEPT[0] <= t <= KEPT[1] + 1e-9:
            row[HIS] = him.clear(played(drill, t))
    for i, row in enumerate(clips["fall"]):
        t = i / (len(clips["fall"]) - 1)
        if t < end[1][0]:
            row[HIS] = him.clear(played(end, t, 0.7))
    for i, row in enumerate(clips["idle"]):
        row[HIS] = him.row(him.standing(i / len(clips["idle"])))
    # The board mixes neighbouring rows, so between two rows that are clear of the stone the staff is clear too.
    assert min(him.low(row[HIS]) for row in poses) >= M.G.STONE, "rammer through stone"
    files = files | {"poses.f32": poses.tobytes()}
    include_rest(listed["models"], files["mesh.v"], files["skin.v"], poses[0])
    listed["sha256"]["poses.f32"] = hashlib.sha256(files["poses.f32"]).hexdigest()
    return files | {"manifest.json": (json.dumps(listed, sort_keys=True) + "\n").encode()}


def main():
    ask = [a for a in sys.argv[1:] if a != "--check"]
    folder = Path(ask[0]) if ask else PACK
    had = {f: (folder / f).read_bytes() for f in ("manifest.json", "mesh.v", "skin.v", "poses.f32")}
    new = made(had)
    wrong = [f for f in new if new[f] != had[f]]
    if "--check" in sys.argv:
        raise SystemExit(f"{folder}: not what this makes: {', '.join(wrong)}" if wrong else 0)
    for f in wrong:
        (folder / f).write_bytes(new[f])


if __name__ == "__main__":
    main()
