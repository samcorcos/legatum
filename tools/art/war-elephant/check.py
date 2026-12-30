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


def weight(pack, clip, say):
    """Its weight goes through its legs, the men come over late, and it lies still before the renderer lets it sink."""
    turned = lambda m: np.degrees(np.arctan2(-m[0, 2], m[2, 2]))  # noqa: E731
    rows = [pack.poses[clip["first"] + r] for r in range(clip["count"])]
    share = np.linspace(0, 1, clip["count"])
    roll = np.array([-turned(m[B["body"]]) for m in rows])
    for foot in ("hind.left", "fore.left"):
        ankle = np.array(PARTS["legs"][foot][2])
        gone = np.array([np.linalg.norm(m[B[foot + ".foot"]] @ [*ankle, 1] - ankle) for m in rows])
        slip = gone[roll < 15].max()
        say(f"{foot} foot slides before the roll in the fall", f"{slip:.2f}", slip < 0.25)
        knee = [np.degrees(np.arccos(np.clip((np.trace(m[B[foot + ".upper"]][:, :3].T @ m[B[foot + ".lower"]][:, :3]) - 1) / 2, -1, 1))) for m in rows]
        say(f"{foot} knee folds in the fall", f"{max(knee):.0f} degrees", 60 < max(knee) < 130)
    for who in ("mahout", "warrior"):
        behind = roll - np.array([-turned(m[B[who]]) for m in rows])
        say(f"{who} stays behind the roll, then goes past it", f"{behind.max():.0f}, {behind.min():.0f} degrees", behind.max() > 15 and behind.min() < -5)
    settled = [np.abs(m[B["body"]] - rows[-1][B["body"]])[:, 3].max() for m, at in zip(rows, share) if at >= 0.69]
    say("the body moves after it starts to sink", f"{max(settled):.2f}", max(settled) < 0.8)
    rail = np.array([*PARTS["crew"]["warrior"]["left"]["hand"], 1])
    lost = max(np.linalg.norm((m[B["warrior.left.hand"]] - m[B["howdah"]]) @ rail) for m in rows)
    say("the soldier's hand off the rail in the fall", f"{lost:.2f}", lost < 0.3)


def main(folder):
    pack, goal, bad = Pack(folder), PARTS["targets"], []

    def say(what, value, ok=True):
        print(f"{'ok ' if ok else 'BAD'} {what}: {value}")
        if not ok:
            bad.append(what)

    def within(what, value, span):
        say(what, f"{value:.2f} (wanted {span[0]} to {span[1]})", span[0] <= value <= span[1])

    # Check every joint, including the last step back into the first. A knee used to reverse as the foot passed the hip.
    march = pack.list["clips"]["march"]
    walk = pack.poses[march["first"] : march["first"] + march["count"]]
    turns = walk[:, :, :, :3]
    trace = (turns * np.roll(turns, -1, axis=0)).sum((2, 3))
    angle = np.degrees(np.arccos(np.clip((trace.min() - 1) / 2, -1, 1)))
    say("largest turn between march rows", f"{angle:.1f} degrees", angle <= 50)
    # A long stride can keep all the feet level by bending even the legs that carry the animal.
    center = walk[:, B["body"]] @ [0, -6, 19.5, 1]
    drop = np.abs(center[:, 2] - 19.5).max()
    say("height change at the middle of the back", f"{drop:.2f}", drop < 0.15)
    roll = np.degrees(np.arctan2(turns[:, B["body"], 2, 0], turns[:, B["body"], 2, 2]))
    change = np.abs(roll - np.roll(roll, 1)).max()
    say("sideways tilt between march rows", f"{change:.2f} degrees", change < 0.2)
    fore_bends = []
    for foot, points in PARTS["legs"].items():
        hip, knee, ankle = np.column_stack((points, np.ones(3)))
        upper, lower, sole = (walk[:, B[f"{foot}.{part}"]] for part in ("upper", "lower", "foot"))
        gap = np.linalg.norm(lower @ ankle - sole @ ankle, axis=1).max()
        say(f"{foot} ankle gap in the march", f"{gap:.3f}", gap < 0.02)
        down = np.abs((sole @ ankle)[:, 2] - ankle[2]) < 0.05
        a, b = upper @ (knee - hip), lower @ (ankle - knee)
        cosine = (a * b).sum(1) / (np.linalg.norm(a, axis=1) * np.linalg.norm(b, axis=1))
        bends = np.degrees(np.arccos(np.clip(cosine, -1, 1)))
        bend = bends[down].max()
        say(f"{foot} knee bend while bearing weight", f"{bend:.1f} degrees", bend < 20)
        if foot.startswith("fore"):
            fore_bends.append(bends)
    # When a front knee folds, the other should straighten, or the elephant looks as though it is kneeling.
    left, right = fore_bends
    peak = np.maximum(left, right)
    say("front knee bend in the swing", f"{peak.max():.1f} degrees", 30 < peak.max() < 55)
    loaded = np.minimum(left, right)[peak > 30].max(initial=0.)
    say("front knee bend while the other folds", f"{loaded:.1f} degrees", loaded < 10)

    for k in range(len(pack.levels)):
        v, faces, hold = pack.level(k)
        p = v["p"].astype(float)
        bone = hold[:, 0][np.arange(len(p)), hold[:, 1].argmax(1)]
        own = lambda *names: np.isin(bone, [k for n, k in B.items() if n in names or n.split(".")[0] in names])  # noqa: E731
        x, y, z = p.T
        # What the bending costs: one look at the poses for each bone that holds a corner, no more than the pack before it.
        held = int((hold[np.unique(faces), 1] > 0).sum())
        say("bones held, over all corners", f"{held} (at most {goal['shares'][k]})", held <= goal["shares"][k])
        print(f"level {k}: {len(faces)} triangles, {len(p)} corners")
        animal = own("body", "hind", "fore", "head", "ear", "trunk", "tail")
        solid = ~own("stone")
        within("top of the back", z[own("body") & (y < -8) & (y > -16)].max(), goal["back"])
        within("top of the head", z[own("head")].max(), goal["head"])
        within("neck rider's head", z[own("mahout.head")].max(), goal["mahout_head"])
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
                foot = own(f"{'fore' if south > 0 else 'hind'}.{'left' if east > 0 else 'right'}.foot")
                gap = z[foot].min() - top
                edge = np.hypot(x[foot], y[foot])[z[foot] < top + 0.4].max()
                say(f"foot {'east' if east > 0 else 'west'} {'fore' if south > 0 else 'hind'}", f"{gap:+.3f} off the stone, {edge:.1f} out", abs(gap) <= goal["feet_off_stone"] and edge < 18.7)
        # An Asian elephant's ears: against its height at the shoulder, as measured on photographs from the side.
        for side in ("left", "right"):
            q, tall = p[own(f"ear.{side}")], z[own("body")].max() - top
            root = np.array(PARTS["joints"][f"ear.{side}"])
            within(f"{side} ear's height", np.ptp(q[:, 2]) / tall, goal["ear"]["height"])
            within(f"{side} ear's breadth", np.linalg.norm((q - root)[:, :2], axis=1).max() / tall, goal["ear"]["breadth"])
            say(f"{side} ear under the top of the head", f"{q[:, 2].max():.1f}", q[:, 2].max() < z[own("head")].max() - 1.5)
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
            # The man himself: his hands may let go of what they rest on.
            mine, under = np.flatnonzero(own(rider) if rider == "howdah" else bone == B[rider]), np.flatnonzero(own(*seat))
            apart = np.linalg.norm(p[mine][:, None] - p[under][None], axis=2)
            best = np.argsort(apart.min(1))[:12]
            pairs.append((rider, mine[best], under[apart.argmin(1)[best]]))
        for name, clip in pack.list["clips"].items():
            rows = range(clip["first"], clip["first"] + clip["count"], 3)
            rest = pack.posed(k, 0)
            for rider, a, b in pairs if k == 0 else ():
                part = max(np.abs(np.linalg.norm(q[a] - q[b], axis=1) - np.linalg.norm(p[a] - p[b], axis=1)).max() for q in (pack.posed(k, r) for r in rows))
                say(f"{rider} leaves its seat in the {name}", f"{part:.2f}", part < 0.7)
            if k == 0:
                # The driver's knees are behind the ears: an ear may lie against a leg, but not go into it.
                # He sits on the body, so his legs move with it: from knee to ankle to toe, each as thick as crew.py makes it.
                ears = faces[own("ear")[faces].all(1)]
                bones = np.array([list(PARTS["crew"]["mahout"]["legs"].values())])[0]
                line = np.concatenate([a + (b - a) * np.linspace(0, 1, 12)[:, None] for a, b in zip(bones, bones[1:])])
                line = np.vstack([line, line * [-1, 1, 1]])
                thick = np.tile(np.r_[np.interp(np.linspace(0, 1, 12), [0, 0.16, 0.3, 0.66, 1], [0.95, 0.9, 0.7, 0.5, 0.4]), np.full(12, 0.5)], 2)
                clear = 9.0
                for r in rows:
                    m = pack.poses[r][B["body"]]
                    clear = min(clear, (np.linalg.norm(dots(pack.posed(k, r), ears, 0.6)[:, None] - (line @ m[:, :3].T + m[:, 3])[None], axis=2) - thick).min())
                say(f"ears from the driver's legs in the {name}", f"{clear:.2f}", clear > goal["ear"]["clear_of_leg"])
            last = pack.posed(k, clip["first"] + (clip["count"] - 1 if name == "fall" else round(clip["count"] * clip.get("hit", 0.5))))
            stray = loose(last, faces)
            say(f"loose parts in the {name}", stray or "none", not stray)
            if name == "strike" and k == 0:
                # He must not seem to stab the driver, who sits in front of him.
                spear, man = np.flatnonzero(own("warrior.right.hand"))[::3], np.flatnonzero(own("mahout"))[::3]
                gap = min(np.linalg.norm(q[spear][:, None] - q[man][None], axis=2).min() for q in (pack.posed(k, r) for r in rows))
                say("the soldier's spear from the driver in the strike", f"{gap:.1f}", gap > 5)
            soles = {f"{a}.{b}": (bone == B[f"{a}.{b}.foot"]) & (z < top + 0.6) for a in ("hind", "fore") for b in ("left", "right")}
            if name != "fall":
                # A supporting foot stays flat as it passes under the body. In a walk each goes up once a round, a hind foot and
                # then the fore foot of the same side, and two or more bear weight; in the blow one forefoot stamps.
                up = {}
                for foot, mine in soles.items():
                    soles_at = np.array([pack.posed(k, r)[mine] for r in range(clip["first"], clip["first"] + clip["count"])])
                    off = np.linalg.norm(soles_at - rest[mine], axis=2).max(1)
                    if name == "march":
                        off = soles_at[:, :, 2].min(1) - top
                        down = off <= 0.05
                        step = soles_at[:, :, 1].mean(1)
                        back = (step - np.roll(step, -1))[down & np.roll(down, -1)]
                        say(f"{foot} sweeps back in the march", f"{back.sum():.2f}", back.sum() > 2.8 and back.min() > 0)
                    deep = soles_at[:, :, 2].min() - top
                    say(f"{foot} foot goes into the stone in the {name}", f"{deep:+.2f}", deep > -0.25)
                    up[foot] = off > 0.05
                most = sum(up.values()).max()
                say(f"feet in the air at once in the {name}", most, most <= {"march": 2, "strike": 1, "idle": 0}[name])
                if name == "march":
                    support = sum(~(u | np.roll(u, -1)) for u in up.values())
                    say("feet supporting the walk between rows", f"{support.min()} to {support.max()}",
                        support.min() >= 2 and np.mean(support >= 3) >= 0.8)
                    starts = {foot: np.flatnonzero(u & ~np.roll(u, 1)) for foot, u in up.items()}
                    once = all(len(s) == 1 for s in starts.values())
                    order = sorted(starts, key=lambda foot: starts[foot][0]) if once else []
                    say("footfalls in the march", " ".join(order), order == ["hind.left", "fore.left", "hind.right", "fore.right"])
            if name == "fall":
                low = min(pack.posed(k, r)[solid][:, 2].min() for r in rows)
                say("lowest in the fall", f"{low:.2f}", low > -2.5)
                if k == 0:
                    weight(pack, clip, say)
    size = sum(f.stat().st_size for f in pack.folder.iterdir())
    say("bytes", size, size <= goal["bytes"])
    say("bones", pack.list["bones"], pack.list["bones"] == len(PARTS["bones"]))
    say("clips", sorted(pack.list["clips"]), sorted(pack.list["clips"]) == ["fall", "idle", "march", "strike"])
    right = all(hashlib.sha256((pack.folder / f).read_bytes()).hexdigest() == h for f, h in pack.list["sha256"].items())
    say("files match their list", right, right)
    sys.exit(f"{len(bad)} missed: {', '.join(bad)}" if bad else 0)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "assets/tabletop/unit-elephant")
