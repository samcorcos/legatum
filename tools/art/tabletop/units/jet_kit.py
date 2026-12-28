"""What jet_fighter.py and stealth_fighter.py share: their paint sheet, soft shade, clips, measure check and pack writer.

Shapes are given as shares of the real aircraft's length, from its nose back, so they can be read against a drawing.
x runs across the wings, y toward the nose, z up. NumPy and Pillow."""
import hashlib, io, json, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import numpy as np
from PIL import Image
import jets
from jets import CORNER, PACKS, SOURCE, SS, far, inside, mix, noise, rgb, smooth

SIDE = 1024
STONE = 768, 0  # Where the stone's own 256 x 256 lies on this sheet. On the old one it lies at 512, 0.
HELD = np.array([0.0, 1.0, 21.0])  # Where the rod's head sits in the body: it turns about this.


class Patch(jets.Patch):
    """A window on 0 to 1 both ways. A texel's place on the aircraft is worked out from the shape itself."""

    def __init__(self, x, y, w, h):
        super().__init__(x, y, w, h, (0, 1), (0, 1))

    def uv(self, a, b):
        x, y, w, h = self.box
        return np.stack([np.clip(x + w * a, x + 1, x + w - 1), np.clip(y + h * b, y + 1, y + h - 1)], -1) / SIDE


class Airframe(jets.Craft):
    """Parts have names, so that they can be measured, and `buried` says which corners lie within the body."""

    def __init__(self, buried):
        super().__init__()
        self.buried, self.named = buried, {}

    def name(self, name, first):
        """Everything added since `first` triangles sheets ago."""
        self.named[name] = self.named.get(name, []) + [np.concatenate(self.p[first:]).reshape(-1, 3)]

    def light(self, at, n, p, rays=96, reach=9.0):
        k = np.arange(rays) + 0.5
        z, a = 1 - 2 * k / rays, k * 2.39996
        d = np.stack([np.sqrt(1 - z * z) * np.cos(a), np.sqrt(1 - z * z) * np.sin(a), z], 1)
        share = np.maximum(n @ d.T - 0.05, 0)
        e1, e2, start = p[:, 1] - p[:, 0], p[:, 2] - p[:, 0], at + 0.12 * n
        face = np.cross(e1, e2)
        aim = lambda m, s: s @ m.T - (p[:, 0] * m).sum(1)

        def one(r):
            w, some = d[r], np.flatnonzero(share[:, r])
            det = -(face @ w)
            det, s = np.where(np.abs(det) < 1e-9, 1e-9, det), start[some]
            u, v, t = aim(np.cross(w, e2), s) / det, aim(np.cross(e1, w), s) / det, aim(face, s) / det
            out = np.zeros(len(at))
            out[some] = share[some, r] * ~((u >= 0) & (v >= 0) & (u + v <= 1) & (t > 0) & (t < reach)).any(1)
            return out

        with ThreadPoolExecutor(2) as pool:
            seen = sum(pool.map(one, range(rays)))
        lit = np.maximum(0.5, seen / share.sum(1))
        # A corner inside the body sees nothing. It takes the light of the nearest corner of its kind that does.
        hid = self.buried(at)
        for k in np.flatnonzero(hid):
            off = np.linalg.norm(at - at[k], axis=1) + 4 * (1 - n @ n[k]) + 1e6 * hid
            lit[k] = max(lit[k], lit[off.argmin()])
        return np.round(lit, 2)


def lines(c, a, b, runs, dark=0.55, wide=1.0, light=0.06):
    """Panel lines, in the units of a and b: jets.seam with a finer worn edge."""
    for pts in runs:
        d = far(a, b, pts)
        c = c * (1 + light * smooth(1 - np.abs(d - 2.2 * wide) / (1.4 * wide)))[..., None]
        c = c * (1 - (1 - dark) * smooth(1.5 - d / wide))[..., None]
    return c


def box(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]


# ---- movement ----
def turn(pitch, roll, yaw):
    """Degrees: the nose up, the right wing down, the nose to the right."""
    p, r, y = np.radians([pitch, roll, yaw])
    X = np.array([[1, 0, 0], [0, np.cos(p), -np.sin(p)], [0, np.sin(p), np.cos(p)]])
    Y = np.array([[np.cos(r), 0, np.sin(r)], [0, 1, 0], [-np.sin(r), 0, np.cos(r)]])
    Z = np.array([[np.cos(y), np.sin(y), 0], [-np.sin(y), np.cos(y), 0], [0, 0, 1]])
    return Z @ X @ Y


def clip(keys, count, loop=False):
    """Rows of the body's bone. A key is (share, across, along, up, pitch, roll, yaw), turned about the rod's head. Between
    keys the speed is even on both sides of each, and nought at the ends."""
    k = np.asarray(keys, float)
    t, v = k[:, 0], k[:, 1:]
    slope = np.zeros_like(v)
    h, d = np.diff(t)[:, None], np.diff(v, axis=0) / np.diff(t)[:, None]
    # No overshoot: level at every turning point (Fritsch and Carlson's rule).
    same = d[:-1] * d[1:] > 0
    w0, w1 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
    slope[1:-1] = np.where(same, (w0 + w1) / np.where(same, w0 / np.where(d[:-1] == 0, 1, d[:-1]) + w1 / np.where(d[1:] == 0, 1, d[1:]), 1), 0)
    out = np.tile(np.eye(3, 4), (count, 2, 1, 1))
    for i in range(count):
        s = i / (count if loop else count - 1)
        j = min(np.searchsorted(t, s, "right") - 1, len(t) - 2)
        g, q = t[j + 1] - t[j], (s - t[j]) / (t[j + 1] - t[j])
        x = ((1 + 2 * q) * (1 - q) ** 2 * v[j] + q * q * (3 - 2 * q) * v[j + 1] + g * (q * (1 - q) ** 2 * slope[j] - q * q * (1 - q) * slope[j + 1]))
        r = turn(*x[3:])
        out[i, 1] = np.c_[r, HELD + x[:3] - r @ HELD]
    return out


def landed(rows, body):
    """Lift each row in which a corner of the body would be under the stone, or under the grass beyond it."""
    for m in rows[:, 1]:
        p = body @ m[:, :3].T + m[:, 3]
        floor = 2.77 * (1 - smooth((np.hypot(p[:, 0], p[:, 1]) - 13) / 5))
        m[2, 3] += max(0, (floor - p[:, 2]).max())
    return rows


# ---- the stand: height, its front and back edges, and half its thickness ----
STAND = np.array([(2.7, -5.76, 3.76, 1.65), (3.2, -5.42, 2.8, 1.48), (4, -5.17, 1.97, 1.34), (5.4, -5.06, .85, 1.12), (7, -5.02, .02, .97), (10, -4.8, -1, .78), (13, -4.3, -1.1, .68), (16, -3.35, -.45, .6), (19, -1.98, .78, .56), (22.4, -.35, 2.35, .54)])


def stand(near):
    """One closed, smooth blade in place of the first packs' stand, whose edges had slits. Its head follows the body."""
    craft = jets.Craft()
    a = np.linspace(0, 2 * np.pi, 13 if near else 7)
    rows = STAND if near else STAND[[0, 2, 4, 6, 7, 8, 9]]
    z, back, front, half = rows.T[..., None]
    s, c = np.sin(a), np.cos(a)
    q = np.stack(np.broadcast_arrays(half * np.sign(s) * np.abs(s) ** .7, (front + back) / 2 + (front - back) / 2 * np.sign(c) * np.abs(c) ** .85, z + 0 * a), -1)
    q[:, -1] = q[:, 0]
    uv = np.broadcast_to((np.array([736.5, 177.5]) + (STONE[0] - 512, STONE[1])) / SIDE, (*q.shape[:2], 2))
    craft.sheet(q, uv, np.concatenate([0 * z, (front + back) / 2, z], 1), .294, 70)
    v, tri = craft.done()
    part = np.rint(255 * (v["p"][:, 2] - 2.7) / 19.7).astype("u1")
    hold = np.zeros((len(v), 8), "u1")
    hold[:, 1], hold[:, 4], hold[:, 5] = 1, 255 - part, part
    return v, tri, hold


# ---- the pack ----
def build(name, craft, paint, ground, clips, out):
    was = lambda file: subprocess.check_output(["git", "show", f"{SOURCE}:{PACKS}/unit-{name}/{file}"])
    manifest = json.loads(was("manifest.json"))
    corners, indices = np.frombuffer(was("mesh.v"), CORNER), np.frombuffer(was("mesh.i"), "<u2")
    skins = np.frombuffer(was("skin.v"), "u1").reshape(-1, 8)
    files = {"mesh.v": bytearray(), "mesh.i": bytearray(), "skin.v": bytearray()}
    model, every, sizes = manifest["models"][name], [], []
    for level, near in zip(model["levels"], (True, False), strict=True):
        v, tri = craft(near).done()
        # The stone is kept as it was. The aircraft's own corners hang on bone 1 alone.
        (a, n), (b, m) = level["corners"], level["indices"]
        skin, tris, old = skins[a : a + n], indices[b : b + m].reshape(-1, 3), corners[a : a + n].copy()
        kept = (skin[:, 0] == 0) & (old["extra"][:, 1] != 75)  # The old stand's shine, and nothing else's.
        old["uv"] = np.rint((old["uv"] / 65535 * (768, 512) + (STONE[0] - 512, STONE[1])) / SIDE * 65535)
        sizes.append(len(tri))
        body = v["p"].astype(float) if near else body
        tris = (np.cumsum(kept) - 1)[tris[kept[tris].all(1)]] + len(v)
        hold = np.zeros((len(v), 8), "u1")
        hold[:, [0, 4]] = 1, 255
        foot, blade, bend = stand(near)
        tri = np.vstack([tri, tris, blade + len(v) + kept.sum()])
        v = np.concatenate([v, old[kept], foot])
        level["corners"], level["indices"] = [len(files["mesh.v"]) // 24, len(v)], [len(files["mesh.i"]) // 2, tri.size]
        files["mesh.v"] += v.tobytes()
        files["mesh.i"] += tri.astype("<u2").tobytes()
        files["skin.v"] += np.vstack([hold, skin[kept], bend]).tobytes()
        every.append(v["p"])
    every = np.concatenate(every)
    model["radius"] = round(float(np.hypot(*every[:, :2].T).max()), 3)
    model["high"] = round(float(every[:, 2].max()), 3)
    sheet = np.broadcast_to(ground, (SIDE, SIDE, 3)).copy()
    old = np.asarray(Image.open(io.BytesIO(was("paint.webp"))).convert("RGB")) / 255
    sheet[STONE[1] : STONE[1] + 256, STONE[0] :] = old[:256, 512:]
    paint(sheet)
    picture = io.BytesIO()
    Image.fromarray(np.rint(sheet * 255).astype("u1")).save(picture, "WEBP", quality=manifest["paint"]["quality"], method=6)
    manifest["paint"]["size"] = [SIDE, SIDE]
    rows, first = [np.eye(3, 4)[None, None].repeat(2, 1)], 1
    manifest["clips"] = {}
    for clip_, (keys, about) in clips.items():
        moved = clip(keys, about["count"], about.get("loop", False))
        rows.append(landed(moved, body) if clip_ == "fall" else moved)
        manifest["clips"][clip_] = {"first": first, **about}
        first += about["count"]
    poses = np.concatenate(rows)
    manifest["poses"] = len(poses)
    files |= {"paint.webp": picture.getvalue(), "poses.f32": np.round(poses, 5).astype("<f4").tobytes()}
    pack = out / f"unit-{name}"
    pack.mkdir(parents=True, exist_ok=True)
    for file, data in files.items():
        (pack / file).write_bytes(data)
        manifest["sha256"][file] = hashlib.sha256(data).hexdigest()
    (pack / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")
    print(name, "triangles", [r["indices"][1] // 3 for r in model["levels"]], "aircraft", sizes, "bytes", sum(map(len, files.values())), "paint", len(files["paint.webp"]),
          "radius", model["radius"], "high", model["high"])


def measured(craft, parts, unit, nose):
    """Each part's box as shares of the length, against the table of the real aircraft. A span may be off by a twentieth of itself,
    a place by a twentieth of its distance or a two-hundredth of the length, whichever is more."""
    wrong = []
    for name, want in parts["parts"].items():
        p = np.concatenate(craft.named[name])
        low, high = p.min(0), p.max(0)
        got = {"from": (nose - high[1]) / unit, "to": (nose - low[1]) / unit, "span": 2 * np.abs(p[:, 0]).max() / unit,
               "low": low[2] / unit - parts["ground"], "high": high[2] / unit - parts["ground"]}
        for key, w in want.items():
            if key in got:
                ok = abs(got[key] - w) <= max(0.05 * abs(w), 0 if key == "span" else 0.005)
                print(f"  {name:9}{key:6}{w:7.3f}{got[key]:7.3f}{'' if ok else '  WRONG'}")
                wrong += [] if ok else [f"{name} {key}"]
    if wrong:
        sys.exit(f"off by more than 5%: {wrong}")


def main(name, craft, paint, ground, clips, parts, unit, nose):
    out = Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else PACKS
    measured(craft(True), parts, unit, nose)
    build(name, craft, paint, ground, clips, out)
