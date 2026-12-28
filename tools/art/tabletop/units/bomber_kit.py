"""What the two jet bombers' builders share: bones, movement, the pack's files, and the check against the real aircraft.

Both airframes are drawn in feet: x across, y toward the nose, z up. The stone and its stand, with their part of the sheet, come
from the packs as they were at jets.SOURCE. Bones: 0 the stone, 1 the airframe, 2 and 3 the inner and outer left wing (-x),
4 and 5 the right one, 6 and 7 the bay doors, then the bombs, one each."""
import hashlib, io, json, subprocess
from pathlib import Path
import numpy as np
from PIL import Image
import jets
from jets import CORNER, PACKS, SOURCE, Craft

HELD = np.array([0, 1, 22.0])  # Where the stand carries it, on the map's scale.
STRIKE, FALL, IDLE, HIT = 36, 30, 24, 0.35
ease = lambda t: np.clip(t, 0, 1) ** 2 * (3 - 2 * np.clip(t, 0, 1))


# ---- shape ----
class Airframe:
    """Parts by name, each with the bones it hangs on. `scale` is map units to a foot, `at` the map's place of the origin."""

    def __init__(self, scale, at):
        self.scale, self.at, self.parts, self.buried = scale, np.array(at, float), [], {}

    def part(self, name, hold, own=False):
        """`hold` gives the four bones and shares of places in feet. A part of its own is lit without the rest round it."""
        craft = Craft()
        self.parts.append((name, craft, hold, own))
        return craft

    def box(self, name):
        """The low and high corner in feet of all that has this name."""
        p = np.concatenate([q.reshape(-1, 3) for n, c, *_ in self.parts if n == name for q in c.p])
        return p.min(0), p.max(0)

    def done(self):
        out, first = [], 0
        for _, c, _, _ in self.parts:
            c.p = [q * self.scale + self.at for q in c.p]
        whole = np.concatenate([q for _, c, _, own in self.parts if not own for q in c.p])
        for name, c, hold, own in self.parts:
            v, tri = c.done(None if own else whole)
            if name in self.buried:  # What lies inside the hull takes the light of the nearest corner that doesn't, or it darkens its whole face.
                p, n = v["p"].astype(float), v["n"][:, :3] / 127.0
                dim = self.buried[name]((p - self.at) / self.scale)
                near = np.linalg.norm(p[dim][:, None] - p[~dim][None], axis=2) + 9 * (n[dim] @ n[~dim].T < 0.4)
                v["n"][dim, 3] = v["n"][~dim, 3][near.argmin(1)]
            out.append((v, tri + first, hold((v["p"].astype(float) - self.at) / self.scale)))
            first += len(v)
        return [np.concatenate(q) for q in zip(*out)]


def on(bone):
    return lambda p: np.tile(np.array([bone, 0, 0, 0, 255, 0, 0, 0], "u1"), (len(p), 1))


def wings(inner, outer, x=None):
    """Shares of the airframe and the two bones of a wing. `x` fixes a pod to its own place on the wing."""

    def hold(p):
        far = np.abs(p[:, 0]) if x is None else np.full(len(p), abs(x))
        right = p[:, 0] > 0 if x is None else np.full(len(p), x > 0)
        a, b = ease((far - inner[0]) / (inner[1] - inner[0])), ease((far - outer[0]) / (outer[1] - outer[0]))
        two, three = np.rint(255 * a * (1 - b)), np.rint(255 * a * b)
        zero = np.zeros(len(p))
        return np.stack([1 + zero, 2 + 2 * right, 3 + 2 * right, zero, 255 - two - three, two, three, zero], 1).astype("u1")

    return hold


def bomb(craft, patch, at, long, wide, sides, near):
    """A slender bomb that hangs nose forward, and its four fins."""
    x, y, z = at
    r, a = wide / 2, jets.ring(sides)
    rows = [(0.5, 0.02), (0.44, 0.45), (0.3, 0.92), (0.1, 1), (-0.2, 0.75), (-0.42, 0.32), (-0.5, 0.3)] if near else [(0.5, 0.02), (0.2, 1), (-0.5, 0.3)]
    q = np.array([[(x + r * w * np.sin(t), y + long * s, z + r * w * np.cos(t)) for t in a] for s, w in rows])
    q[:, -1] = q[:, 0]
    along = np.array([[0.5 - s] * (sides + 1) for s, _ in rows])
    craft.sheet(q, patch.uv(along, np.broadcast_to(np.linspace(0, 1, sides + 1), along.shape)), np.stack([q[:, :-1, i].mean(1) for i in range(3)], 1), 0.3, 60)
    for n in ((1, 1), (1, -1)) if near else ():
        n = np.array(n) / 2 ** 0.5 * r * 1.25
        ring = np.array([[(x - n[0], y - long * 0.33, z - n[1]), (x + n[0], y - long * 0.33, z + n[1])], [(x - n[0], y - long * 0.5, z - n[1]), (x + n[0], y - long * 0.5, z + n[1])]])
        for way in (1, -1):
            craft.sheet(ring, patch.uv(np.array([[0.85, 0.85], [1, 1]]), np.array([[0, 1], [0, 1.0]])), np.array([n[1], 0, -n[0]]) * way, 0.3, 20, new=way == 1)


# ---- movement: 3 x 4 matrices on the map's scale ----
def turned(bank=0.0, down=0.0, yaw=0.0):
    """Degrees: the right wing down, the nose down, and the nose to the left."""
    (cb, cd, cy), (sb, sd, sy) = (f(np.radians([bank, down, yaw])) for f in (np.cos, np.sin))
    return (np.array([[cb, 0, sb], [0, 1, 0], [-sb, 0, cb]]) @ np.array([[1, 0, 0], [0, cd, sd], [0, -sd, cd]])
            @ np.array([[cy, -sy, 0], [sy, cy, 0], [0, 0, 1]]))


def about(turn, joint, move=(0, 0, 0)):
    return np.c_[turn, np.asarray(joint) + move - turn @ joint]


def after(a, b):
    """First b, then a."""
    return np.c_[a[:, :3] @ b[:, :3], a[:, :3] @ b[:, 3] + a[:, 3]]


def track(keys, t):
    """Smoothly through rows of (time, values ...), at rest at either end."""
    k = np.array(keys, float)
    x, v = k[:, 0], k[:, 1:]
    slope = np.zeros_like(v)
    slope[1:-1] = (v[2:] - v[:-2]) / (x[2:] - x[:-2])[:, None]
    flat = (v[1:-1] - v[:-2]) * (v[2:] - v[1:-1]) <= 0
    slope[1:-1][flat] = 0
    i = int(np.clip(np.searchsorted(x, t, "right") - 1, 0, len(x) - 2))
    h = x[i + 1] - x[i]
    s = np.clip((t - x[i]) / h, 0, 1)
    return ((1 + 2 * s) * (1 - s) ** 2 * v[i] + s * (1 - s) ** 2 * h * slope[i] + s * s * (3 - 2 * s) * v[i + 1] + s * s * (s - 1) * h * slope[i + 1])


class Movement:
    """`hinge` is how far out each wing bone bends, `doors` the hinge line of the right door, in feet; `bombs` where they hang."""

    def __init__(self, frame, hinge, doors, bombs):
        self.map = lambda p: np.asarray(p, float) * frame.scale + frame.at
        self.hinge, self.doors, self.bombs = hinge, doors, bombs

    def row(self, t, body, flex=(0, 0), door=0.0, bombs=None):
        """One row, for the time `t`. `flex` is how many degrees each wing (left, right) bends upward, shared by its two joints."""
        out = [np.eye(3, 4), body]
        for side, bend in zip((-1, 1), flex):
            inner = after(body, about(turned(-side * bend * 0.45), self.map((side * self.hinge[0][0], 0, self.hinge[0][1]))))
            out += [inner, after(inner, about(turned(-side * bend * 0.55), self.map((side * self.hinge[1][0], 0, self.hinge[1][1]))))]
        for side in (-1, 1):
            out.append(after(body, about(turned(-side * door), self.map((side * self.doors[0], 0, self.doors[1])))))
        return np.array([*out, *(bombs or [body] * len(self.bombs))])

    def strike(self, keys, open_, gap, fall=0.27, ahead=2.0):
        """Rows of (time, bank, nose down, yaw, aside, up, flex). Bombs leave from HIT on, `gap` apart, and strike the stone's top."""
        at = lambda t: (lambda k: (about(turned(*k[:3]), HELD, (k[3], 0, k[4])), k[5]))(track(keys, t))
        rows = []
        for t in np.arange(STRIKE) / (STRIKE - 1):
            body, flex = at(t)
            own = []
            for n, hang in enumerate(self.bombs):
                left, middle = HIT + gap * n, self.map(hang)
                s = (t - left) / fall
                if s <= 0:
                    own.append(body)
                    continue
                free = at(left)[0]
                start = free[:, :3] @ middle + free[:, 3]
                # It keeps the aircraft's way on, and falls ever faster, nose first.
                s = min(s, 1.15)  # On into the stone, where it is let go.
                way = np.array([0, ahead * s, (3.4 - start[2]) * s * s])
                size = 1.0 if s < 1.15 else 0.0
                if t > 0.9:  # Back in the bay, unseen.
                    size, start, way = ease((t - 0.9) / 0.1), body[:, :3] @ middle + body[:, 3], 0
                turn = body[:, :3] if t > 0.9 else free[:, :3] @ turned(down=52 * min(s, 1) ** 1.3)
                own.append(np.c_[turn * size, start + way - turn @ middle * size])
            rows.append(self.row(t, body, (flex, flex), open_ * ease((t - 0.14) / 0.15) * (1 - ease((t - 0.72) / 0.16)), own))
        return rows

    def fall(self, keys):
        """Rows of (time, bank, nose down, yaw, aside, up, left flex, right flex)."""
        rows = []
        for t in np.arange(FALL) / (FALL - 1):
            k = track(keys, t)
            rows.append(self.row(t, about(turned(*k[:3]), HELD, (k[3], 0, k[4])), k[5:]))
        return rows

    def idle(self, bank, bob, flex):
        """It rides the wind: a slow lean from side to side with a smaller, quicker give on top. The tips follow a little late, and it goes
        over the way it leans."""
        side = lambda t: 0.74 * np.sin(2 * np.pi * t) + 0.26 * np.sin(2 * np.pi * (3 * t + 0.2))
        rise = lambda t: np.sin(2 * np.pi * (2 * t + 0.1))
        rows = []
        for t in np.arange(IDLE) / IDLE:
            body = about(turned(bank * side(t), 1.1 * np.sin(2 * np.pi * (t + 0.3)), 1.2 * side(t - 0.1)), HELD, (0.5 * side(t), 0.3 * rise(t + 0.2), bob * rise(t)))
            late = -flex * rise(t - 0.06)
            lean = 0.35 * flex * side(t - 0.08)
            rows.append(self.row(t, body, (late - lean, late + lean)))
        return rows


# ---- the check against the real aircraft ----
def check(frame, table):
    """Every measure in the table, against the parts themselves, in feet. A size (span, long, high) may be off by a twentieth of
    itself, a place by a twentieth of its distance or a four-hundredth of the length, whichever is more."""
    worst = 0
    for name, real in table["parts"].items():
        low, high = frame.box(name)
        found = dict(span=high[0] - low[0], long=high[1] - low[1], high=high[2] - low[2], front=table["origin"] - high[1], back=table["origin"] - low[1],
                     middle=(low[0] + high[0]) / 2, foot=low[2], top=high[2])
        for key, want in real.items():
            off = abs(found[key] - want)
            allowed = 0.05 * max(abs(want), 0 if key in ("span", "long", "high") else 0.05 * table["length"])
            worst = max(worst, off / allowed)
            if off > allowed:
                raise SystemExit(f"{name}.{key}: {found[key]:.2f} ft, not {want}")
    print(f"true to its table: the worst part uses {worst:.0%} of what it may be off")


# ---- the pack ----
def build(name, make, table, paint, ground, size, movement, stand=None, seconds=11.0, out=PACKS):
    """Both levels are checked against `table`. `stand` names the pack whose stone and stand it takes, if not its own."""
    was = lambda file, of=stand or name: subprocess.check_output(["git", "show", f"{SOURCE}:{PACKS}/unit-{of}/{file}"])
    manifest, held = json.loads(was("manifest.json", name)), json.loads(was("manifest.json"))["models"][stand or name]
    corners, indices = np.frombuffer(was("mesh.v"), CORNER), np.frombuffer(was("mesh.i"), "<u2")
    skins = np.frombuffer(was("skin.v"), "u1").reshape(-1, 8)
    files = {"mesh.v": bytearray(), "mesh.i": bytearray(), "skin.v": bytearray()}
    model, every = manifest["models"][name], []
    old = np.asarray(Image.open(io.BytesIO(was("paint.webp"))).convert("RGB")) / 255
    for level, from_, near in zip(model["levels"], held["levels"], (True, False), strict=True):
        frame = make(near)
        check(frame, table)
        v, tri, hold = frame.done()
        (a, n), (b, m) = from_["corners"], from_["indices"]
        skin, tris, stone = skins[a : a + n], indices[b : b + m].reshape(-1, 3), corners[a : a + n].copy()
        kept = skin[:, 0] == 0  # The stone and the stand. The old aircraft hung on bone 1 alone.
        tris = (np.cumsum(kept) - 1)[tris[kept[tris].all(1)]] + len(v)
        stone["uv"] = np.rint(stone["uv"] * np.array([old.shape[1] / size[0], old.shape[0] / size[1]]))
        v, tri = np.concatenate([v, stone[kept]]), np.vstack([tri, tris])
        level["corners"], level["indices"] = [len(files["mesh.v"]) // 24, len(v)], [len(files["mesh.i"]) // 2, tri.size]
        files["mesh.v"] += v.tobytes()
        files["mesh.i"] += tri.astype("<u2").tobytes()
        files["skin.v"] += np.vstack([hold, skin[kept]]).tobytes()
        every.append(v["p"])
    every = np.concatenate(every)
    model["radius"], model["high"] = round(float(np.hypot(*every[:, :2].T).max()), 3), round(float(every[:, 2].max()), 3)
    sheet = np.broadcast_to(ground, (size[1], size[0], 3)).copy()
    sheet[:256, 512:768] = old[:256, 512:]
    paint(sheet)
    picture = io.BytesIO()
    Image.fromarray(np.rint(sheet * 255).astype("u1")).save(picture, "WEBP", quality=manifest["paint"]["quality"], method=6)
    clips = dict(strike=movement[0], fall=movement[1], idle=movement[2])
    rest = movement[2][0] * 0 + np.eye(3, 4)
    poses = np.array([rest, *(row for rows in clips.values() for row in rows)])
    first = 1
    for key, rows in clips.items():
        manifest["clips"].setdefault(key, {}).update(first=first, count=len(rows))
        first += len(rows)
    manifest["clips"]["idle"].update(loop=True, seconds=seconds)
    manifest["bones"], manifest["poses"], manifest["paint"]["size"] = poses.shape[1], len(poses), list(size)
    files |= {"paint.webp": picture.getvalue(), "poses.f32": np.round(poses, 5).astype("<f4").tobytes()}
    pack = Path(out) / f"unit-{name}"
    pack.mkdir(parents=True, exist_ok=True)
    for file, data in files.items():
        (pack / file).write_bytes(data)
        manifest["sha256"][file] = hashlib.sha256(data).hexdigest()
    (pack / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")
    print(name, [r["indices"][1] // 3 for r in model["levels"]], [r["corners"][1] for r in model["levels"]], sum(map(len, files.values())), len(files["paint.webp"]), model["radius"], model["high"])
