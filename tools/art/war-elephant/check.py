"""Measure the War Elephant's pack against parts.json, and against the Horseman beside it.

python3 tools/art/war-elephant/check.py [folder]
"""

import hashlib
import json
from pathlib import Path
import sys

import numpy as np

HERE = Path(__file__).resolve().parent
PARTS = json.loads((HERE / "parts.json").read_text())
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
B = {name: k for k, name in enumerate(PARTS["bones"])}


class Pack:
    def __init__(self, folder):
        self.folder = Path(folder)
        self.list = json.loads((self.folder / "manifest.json").read_text())
        read = lambda name, kind: np.frombuffer((self.folder / name).read_bytes(), kind)  # noqa: E731
        self.v, self.i = read("mesh.v", CORNER), read("mesh.i", "<u2")
        self.hold = read("skin.v", "u1").reshape(-1, 2, 4)
        self.poses = read("poses.f32", "<f4").reshape(-1, self.list["bones"], 3, 4).astype(float)
        self.levels = next(iter(self.list["models"].values()))["levels"]

    def level(self, k):
        (a, n), (b, m) = self.levels[k]["corners"], self.levels[k]["indices"]
        return self.v[a : a + n], self.i[b : b + m].reshape(-1, 3).astype(int), self.hold[a : a + n]

    def posed(self, k, row):
        v, _, hold = self.level(k)
        m = (self.poses[row][hold[:, 0]] * (hold[:, 1] / 255)[..., None, None]).sum(1)
        return np.einsum("nij,nj->ni", m[:, :, :3], v["p"]) + m[:, :, 3]


def dots(p, faces, step):
    """Points all over a surface, no further apart than `step`."""
    q = p[faces]
    sides = np.minimum(np.ceil(np.linalg.norm(q - np.roll(q, 1, axis=1), axis=2).max(1) / step), 63)
    out = []
    for n in range(1, 64):
        a, b = np.divmod(np.arange((n + 1) ** 2), n + 1)
        share = np.stack([a, b, n - a - b], 1)[a + b <= n] / n
        out.append(np.einsum("ks,nsj->nkj", share, q[sides == n]).reshape(-1, 3))
    return np.concatenate(out)


def loose(p, faces, step=0.35):
    """The middles of the separate things a shape is, but for the largest, when whatever comes within about `step` of something else counts as touching it."""
    cells = np.floor(dots(p, faces, step * 0.7) / step).astype(int)
    cells = np.unique(cells + 512, axis=0)
    key = cells @ [1 << 22, 1 << 11, 1]
    group = np.arange(len(key))
    links = []
    for dx, dy, dz in np.ndindex(3, 3, 3):
        want = key + (np.array([dx, dy, dz]) - 1) @ [1 << 22, 1 << 11, 1]
        at = np.minimum(np.searchsorted(key, want), len(key) - 1)
        hit = key[at] == want
        links.append(np.stack([np.flatnonzero(hit), at[hit]], 1))
    a, b = np.concatenate(links).T
    while True:
        low = group.copy()
        np.minimum.at(low, a, group[b])
        low = low[low]
        if (low == group).all():
            names, sizes = np.unique(group, return_counts=True)
            return [((cells[group == g].mean(0) - 511.5) * step).round(1).tolist() for g in np.delete(names, sizes.argmax())]
        group = low


def main(folder):
    pack, goal, bad = Pack(folder), PARTS["targets"], []

    def say(what, value, ok=True):
        print(f"{'ok ' if ok else 'BAD'} {what}: {value}")
        if not ok:
            bad.append(what)

    def within(what, value, span):
        say(what, f"{value:.2f} (wanted {span[0]} to {span[1]})", span[0] <= value <= span[1])

    for k in range(len(pack.levels)):
        v, faces, hold = pack.level(k)
        p = v["p"].astype(float)
        bone = hold[:, 0][np.arange(len(p)), hold[:, 1].argmax(1)]
        own = lambda *names: np.isin(bone, [B[n] for n in names])  # noqa: E731
        x, y, z = p.T
        print(f"level {k}: {len(faces)} triangles, {len(p)} corners")
        animal = own("body", "feet", "head", "ear.left", "ear.right", "trunk.base", "trunk.middle", "trunk.tip", "tail")
        solid = ~own("stone")
        within("top of the back", z[own("body") & (y < -8) & (y > -16)].max(), goal["back"])
        within("top of the head", z[own("head")].max(), goal["head"])
        within("neck rider's head", z[own("mahout")].max(), goal["mahout_head"])
        within("top of the piece", z.max(), goal["top"])
        within("nose to tail", np.ptp(y[animal]), goal["length"])
        within("body width with its cloth", np.ptp(x[own("body")]), goal["width"])
        far = np.hypot(x[solid], y[solid]).max()
        say("reach from the middle", f"{far:.2f}", far <= goal["reach"])
        stone = np.hypot(x[~solid], y[~solid]).max()
        say("stone", f"{stone:.3f}", abs(stone - goal["stone"]) < 1e-3)
        top = PARTS["stone_top"]
        for east in (1, -1):
            for south in (1, -1):
                foot = own("feet") & (x * east > 0) & ((y > -6) == (south > 0))
                gap = z[foot].min() - top
                edge = np.hypot(x[foot], y[foot])[z[foot] < top + 0.4].max()
                say(f"foot {'east' if east > 0 else 'west'} {'fore' if south > 0 else 'hind'}", f"{gap:+.3f} off the stone, {edge:.1f} out", abs(gap) <= goal["feet_off_stone"] and edge < 18.7)
        # The painting's own view.
        a, e = np.radians(PARTS["reference"]["turn"]), np.radians(PARTS["reference"]["above"])
        across = y[solid] * np.cos(a) + x[solid] * np.sin(a)
        up = z[solid] * np.cos(e) + (y[solid] * np.sin(a) - x[solid] * np.cos(a)) * -np.sin(e)
        ratio = np.ptp(across) / np.ptp(up)
        want = PARTS["reference"]["without_stone_width_to_height"]
        say("width to height in the painting's view", f"{ratio:.3f} (painting {want})", abs(ratio / want - 1) <= 0.1)
        # Flat triangles, but for the stone and the howdah's timber.
        soft = ~(own("stone") | own("howdah"))[faces].all(1)
        n = v["n"][faces][..., :3].astype(int)
        flat = (np.ptp(n, axis=1).max(1) <= 2)[soft].mean()
        say("flat triangles", f"{flat:.1%}", flat <= goal["flat_share"])
        # A pack's cross products point inward, against the corners' own directions.
        q = p[faces]
        cross = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
        wrong = ((cross * n.sum(1)).sum(1) > 0) & (np.linalg.norm(cross, axis=1) > 0.02)
        say("triangles that face the wrong way", f"{wrong.mean():.2%}", wrong.mean() < 0.03)
        # The howdah sits on the back along its whole length: its lowest timber is at or under the top of the cloth.
        box, back = (dots(p, faces[own(who)[faces].all(1)], 0.5) for who in ("howdah", "body"))
        lift = []
        for at in np.linspace(box[:, 1].min() + 1, box[:, 1].max() - 1, 5):
            low, high = (who[(np.abs(who[:, 1] - at) < 0.6) & (np.abs(who[:, 0]) < 7), 2] for who in (box, back))
            lift.append(low.min() - high.max())
        say("howdah over the back, back to front", " ".join(f"{g:+.1f}" for g in lift), max(lift) <= 0.1)
        stray = loose(p, faces)
        say("loose parts", stray or "none", not stray)
        # Each rider or load, and what it rests on: pairs of corners that touch at rest must stay together. Every level moves alike.
        pairs = []
        for rider, seat in (("mahout", ("body", "head")), ("warrior", ("howdah",)), ("howdah", ("body",))):
            mine, under = np.flatnonzero(own(rider)), np.flatnonzero(own(*seat))
            apart = np.linalg.norm(p[mine][:, None] - p[under][None], axis=2)
            best = np.argsort(apart.min(1))[:12]
            pairs.append((rider, mine[best], under[apart.argmin(1)[best]]))
        for name, clip in pack.list["clips"].items():
            rows = range(clip["first"], clip["first"] + clip["count"], 3)
            rest = pack.posed(k, 0)
            for rider, a, b in pairs if k == 0 else ():
                part = max(np.abs(np.linalg.norm(q[a] - q[b], axis=1) - np.linalg.norm(p[a] - p[b], axis=1)).max() for q in (pack.posed(k, r) for r in rows))
                say(f"{rider} leaves its seat in the {name}", f"{part:.2f}", part < 0.7)
            last = pack.posed(k, clip["first"] + (clip["count"] - 1 if name == "fall" else round(clip["count"] * clip.get("hit", 0.5))))
            stray = loose(last, faces)
            say(f"loose parts in the {name}", stray or "none", not stray)
            sole = own("feet") & (z < top + 0.6)
            if name != "fall":
                slip = max(np.linalg.norm(pack.posed(k, r)[sole] - rest[sole], axis=1).max() for r in rows)
                say(f"feet slip in the {name}", f"{slip:.3f}", slip < 0.35)
            else:
                low = min(pack.posed(k, r)[solid][:, 2].min() for r in rows)
                say("lowest in the fall", f"{low:.2f}", low > -2.5)
    size = sum(f.stat().st_size for f in pack.folder.iterdir())
    say("bytes", size, size <= goal["bytes"])
    say("bones", pack.list["bones"], pack.list["bones"] < 20)
    say("clips", sorted(pack.list["clips"]), sorted(pack.list["clips"]) == ["fall", "idle", "strike"])
    right = all(hashlib.sha256((pack.folder / f).read_bytes()).hexdigest() == h for f, h in pack.list["sha256"].items())
    say("files match their list", right, right)
    sys.exit(f"{len(bad)} missed: {', '.join(bad)}" if bad else 0)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "assets/tabletop/unit-elephant")
