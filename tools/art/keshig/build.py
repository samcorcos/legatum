"""Join the Keshig from the shipped Cavalry's horse and the Composite Archer's upper body.

Run from the repository root with Python, NumPy and Pillow. Both source packs are read
from Git, so a second run gives the same files: byte for byte those shipped before the standing clip
with NumPy 1.26.4 on x86-64 Linux, while others differ in the last bits. It takes a few minutes.

The pack it writes has no standing clip, the one difference from the committed pack. Then run
`python3 tools/art/tabletop/idle.py keshig`, which adds it, and `python3 tools/art/tabletop/idle.py --verify`,
which checks it.

Units are map units: x east, y south, z up. The horse faces +y, so the rider's left is +x.
"""

import hashlib
import heapq
import io
import json
from pathlib import Path
import subprocess
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).parents[1] / "tabletop/units"))
from riders_late import Pack as Shipped, groomed  # noqa: E402

SOURCE = "c48ef4dd781d994966224625a1587a833bff102e"
PACK = Path("assets/tabletop/unit-keshig")
CORNER = np.dtype([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("extra", "u1", 4)])
SHEET = np.array([2048, 1792])
MARCH, STRIKE, FALL = slice(1, 61), slice(61, 140), slice(140, 180)

# The rider's bones, in the order march.rs and idle.rs know.
HIPS, CHEST, HEAD, LEFT_ARM, BOW, RIGHT_ARM, RIGHT_HAND, NOCK, ARROW, REINS = (
    18, 19, 20, 21, 22, 25, 26, 27, 30, 31,
)  # fmt: skip
UPPER = [CHEST, HEAD, LEFT_ARM, BOW, RIGHT_ARM, RIGHT_HAND, NOCK, ARROW]

# Where the Composite Archer's own joints lie, before he is seated.
WAIST = np.array([0.6, -2.4, 16.6])
SHOULDER_L, SHOULDER_R = np.array([2.3, 2.4, 24.6]), np.array([1.5, -6.6, 24.2])
ELBOW_R, NOCKING = np.array([-3.4, -6.4, 26.4]), np.array([-0.7, 0.5, 25.1])
GRIP = np.array([-0.8, 13.6, 25.2])
NECK = np.array([1.6, -2.2, 26.0])
SEAT = np.array([-0.2, -1.7, 30.2])
AIM = 40  # degrees to the rider's left of straight ahead
BOW_SCALE = 0.95
CLEAR = 0.7  # the string and arrow stop this much sooner, so the fletching keeps off his coat

# Regions of the sheet: x, y, width, height.
ARCHER_SHEETS = [  # each level's part of the archer's sheet, and where it goes
    ((0, 0, 1024, 1024), (0, 1024, 768, 768)),
    ((1024, 0, 512, 512), (1536, 1024, 512, 512)),
    ((1024, 512, 256, 256), (1536, 1536, 256, 256)),
]
CLOTH, FUR, FELT = (768, 1024, 256, 256), (768, 1280, 256, 192), (768, 1472, 256, 128)
BLUE, OCHRE, CREAM = (47, 60, 83), (158, 112, 48), (196, 178, 146)


def pack(name):
    def read(file):
        path = f"{SOURCE}:assets/tabletop/unit-{name}/{file}"
        return subprocess.check_output(["git", "show", path])

    manifest = json.loads(read("manifest.json"))
    return {
        "manifest": manifest,
        "levels": manifest["models"][name]["levels"],
        "v": np.frombuffer(read("mesh.v"), CORNER),
        "f": np.frombuffer(read("mesh.i"), "<u2").astype(int),
        "h": np.frombuffer(read("skin.v"), "u1").reshape(-1, 8),
        "poses": np.frombuffer(read("poses.f32"), "<f4").reshape(-1, manifest["bones"], 3, 4),
        "paint": np.asarray(Image.open(io.BytesIO(read("paint.webp"))).convert("RGB")),
    }


class Mesh:
    def __init__(self, v, f, h):
        self.v, self.f, self.h = v.copy(), f.copy(), h.copy()

    def pick(self, triangles):
        used, f = np.unique(self.f[triangles], return_inverse=True)
        return Mesh(self.v[used], f.reshape(-1, 3), self.h[used])

    def moved(self, m):
        self.v["p"] = self.v["p"] @ m[:3, :3].T + m[:3, 3]
        n = self.v["n"][:, :3] @ np.linalg.inv(m[:3, :3])
        self.v["n"][:, :3] = unit_bytes(n)
        return self

    def held(self, *shares):
        """Hang the whole part on bones, by (bone, share)."""
        self.h[:] = 0
        for i, (bone, share) in enumerate(shares):
            self.h[:, i], self.h[:, 4 + i] = bone, round(255 * share)
        return self


def unit_bytes(n):
    return np.rint(127 * n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9))


def main_bone(h):
    return h[np.arange(len(h)), h[:, 4:].argmax(1)]


def islands(mesh):
    """The joined part each triangle belongs to. Corners at one place count as one."""
    group = np.unique(mesh.v["p"].round(4), axis=0, return_inverse=True)[1].ravel()
    f = group[mesh.f]
    label = np.arange(group.max() + 1)
    while True:
        low = label.copy()
        np.minimum.at(low, f, label[f].min(1, keepdims=True).repeat(3, 1))
        low = low[low]
        if (low == label).all():
            return label[f[:, 0]]
        label = low


def parts(source, level):
    """The joined parts of a level."""
    row = source["levels"][level]
    (a, n), (b, m) = row["corners"], row["indices"]
    whole = Mesh(source["v"][a : a + n], source["f"][b : b + m].reshape(-1, 3), source["h"][a : a + n])
    of = islands(whole)
    return [whole.pick(of == j) for j in np.unique(of)]


def join(meshes):
    at = np.cumsum([0] + [len(m.v) for m in meshes])
    return Mesh(
        np.concatenate([m.v for m in meshes]),
        np.concatenate([m.f + k for m, k in zip(meshes, at)]),
        np.concatenate([m.h for m in meshes]),
    )


def thin(mesh, count):
    """Collapse the flattest edges until `count` triangles are left. Paint seams and open edges stay."""
    p, f = mesh.v["p"].astype(float), mesh.f
    group = np.unique(p.round(4), axis=0, return_inverse=True)[1].ravel()
    edges = np.sort(group[f[:, [0, 1, 1, 2, 2, 0]]].reshape(-1, 2), 1)
    pair, times = np.unique(edges, axis=0, return_counts=True)
    locked = np.bincount(group)[group] > 1
    locked |= np.isin(group, pair[times == 1])
    cross = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
    area = np.linalg.norm(cross, axis=1, keepdims=True)
    plane = np.hstack([cross, -(cross * p[f[:, 0]]).sum(1, keepdims=True)]) / np.maximum(area, 1e-12)
    quadric = np.zeros((len(p), 4, 4))
    for j in range(3):
        np.add.at(quadric, f[:, j], np.einsum("ni,nj,n->nij", plane, plane, area[:, 0]))
    faces = {i: tuple(t) for i, t in enumerate(f.tolist())}
    around = [set() for _ in p]
    for i, t in faces.items():
        for a in t:
            around[a].add(i)
    stamp = [0] * len(p)
    heap = []

    def offer(a):
        if locked[a]:
            return
        for b in sorted({c for i in around[a] for c in faces[i]} - {a}):
            to = np.append(p[b], 1)
            short = 1e-3 * ((p[a] - p[b]) ** 2).sum()
            heapq.heappush(heap, (float(to @ quadric[a] @ to) + short, a, b, stamp[a], stamp[b]))

    for a in range(len(p)):
        offer(a)
    while len(faces) > count and heap:
        _, a, b, sa, sb = heapq.heappop(heap)
        if stamp[a] != sa or stamp[b] != sb or not around[a]:
            continue
        ring = {c for i in around[a] for c in faces[i]} - {a, b}
        shared = {c for i in around[a] & around[b] for c in faces[i]} - {a, b}
        if ring & {c for i in around[b] for c in faces[i]} != shared or len(shared) != 2:
            continue
        kept = [i for i in around[a] if b not in faces[i]]

        def normal(t):
            x, y, z = (p[c] for c in t)
            n = np.cross(y - x, z - x)
            return n / max(np.linalg.norm(n), 1e-12)

        after = {i: tuple(b if c == a else c for c in faces[i]) for i in kept}
        if any(normal(faces[i]) @ normal(after[i]) < 0.3 for i in kept):
            continue
        for i in around[a] - set(kept):
            for c in faces.pop(i):
                if c != a:
                    around[c].discard(i)
        for i, t in after.items():
            faces[i] = t
            around[b].add(i)
        around[a] = set()
        quadric[b] += quadric[a]
        for c in {b} | ring:
            stamp[c] += 1
        for c in sorted({b} | ring):
            offer(c)
    mesh.f = np.array([faces[i] for i in sorted(faces)])
    return mesh.pick(slice(None))


def unseen(mesh, poses):
    """Triangles that no pose shows from any side or height the map can look from, found with a depth picture of each.

    A picture has 13 texels to a unit. What never fills more than two of them counts as unseen.
    """
    f, size, scale = mesh.f, 1000, 13
    seen = np.zeros(len(f), bool)
    share = mesh.h[:, 4:].astype(float) / 255
    for row in LOOKS:
        m = poses[row].astype(float).round(5)
        bones = sum(m[mesh.h[:, k]] * share[:, k, None, None] for k in range(4))
        x, y, z = mesh.v["p"].astype(float).T
        at = [bones[:, j, 0] * x + bones[:, j, 1] * y + bones[:, j, 2] * z + bones[:, j, 3] for j in range(3)]
        for height in (12, 30, 45, 60, 80):
            up, flat = np.sin(np.radians(height)).round(6), np.cos(np.radians(height)).round(6)
            for turn in np.radians(row % 4 * 5 + np.arange(0, 360, 20 if height < 80 else 90)):
                c, s = np.cos(turn).round(6), np.sin(turn).round(6)
                away = c * at[1] - s * at[0]
                sx = size / 2 + scale * (c * at[0] + s * at[1])
                sy = size / 2 + scale * (up * away - flat * (at[2] - 24))
                near = flat * away + up * (at[2] - 24)
                (ax, bx, cx), (ay, by, cy), (an, bn, cn) = (k[f].T for k in (sx, sy, near))
                area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
                left, top = np.floor(np.minimum(np.minimum(ax, bx), cx)), np.floor(np.minimum(np.minimum(ay, by), cy))
                wide = (np.ceil(np.maximum(np.maximum(ax, bx), cx)) - left).astype(int)
                tall = (np.ceil(np.maximum(np.maximum(ay, by), cy)) - top).astype(int)
                many = np.where(np.abs(area) > 1e-9, wide * tall, 0)
                t = np.repeat(np.arange(len(f)), many)
                step = np.arange(len(t)) - np.repeat(np.cumsum(many) - many, many)
                px, py = left[t] + step % wide[t], top[t] + step // wide[t]
                dx, dy = px + 0.5 - ax[t], py + 0.5 - ay[t]
                u = (dx * (cy - ay)[t] - dy * (cx - ax)[t]) / area[t]
                v = (dy * (bx - ax)[t] - dx * (by - ay)[t]) / area[t]
                hit = (u >= 0) & (v >= 0) & (u + v <= 1)
                t, spot = t[hit], (py[hit] * size + px[hit]).astype(int)
                depth = an[t] + u[hit] * (bn - an)[t] + v[hit] * (cn - an)[t]
                front = np.full(size * size, -np.inf)
                np.maximum.at(front, spot, depth)
                seen |= np.bincount(t[depth >= front[spot] - 1e-6], minlength=len(f)) > 2
    return ~seen


def thin_seams(mesh, corners, fixed, dear):
    """Collapse the flattest edges, along paint seams too, until `corners` are left. Triangles in `fixed` stay.

    `dear` multiplies the cost of what a triangle takes part in.
    """
    p, group = np.unique(mesh.v["p"].astype(float).round(4), axis=0, return_inverse=True)
    group = group.ravel()
    spot = mesh.v["uv"] / 65535 * SHEET
    share = np.zeros((len(mesh.v), 32))
    for k in range(4):
        np.add.at(share, (np.arange(len(mesh.v)), mesh.h[:, k]), mesh.h[:, 4 + k] / 255)
    f = mesh.f
    g = group[f]
    pair, times = np.unique(np.sort(g[:, [0, 1, 1, 2, 2, 0]].reshape(-1, 2), 1), axis=0, return_counts=True)
    locked = np.zeros(len(p), bool)
    locked[pair[times != 2]] = True
    locked[g[fixed]] = True
    cross = np.cross(p[g[:, 1]] - p[g[:, 0]], p[g[:, 2]] - p[g[:, 0]])
    area = np.linalg.norm(cross, axis=1, keepdims=True)
    plane = np.hstack([cross, -(cross * p[g[:, 0]]).sum(1, keepdims=True)]) / np.maximum(area, 1e-12)
    quadric = np.zeros((len(p), 4, 4))
    for j in range(3):
        np.add.at(quadric, g[:, j], np.einsum("ni,nj,n->nij", plane, plane, area[:, 0] * dear))
    faces = {i: tuple(t) for i, t in enumerate(f.tolist())}
    around = [set() for _ in p]
    for i, t in enumerate(g.tolist()):
        for a in t:
            around[a].add(i)
    stamp = [0] * len(p)
    heap = []

    def places(i):
        return {int(group[c]) for c in faces[i]}

    def offer(a):
        if locked[a]:
            return
        for b in sorted({c for i in around[a] for c in places(i)} - {a}):
            to = np.append(p[b], 1)
            short = 1e-3 * ((p[a] - p[b]) ** 2).sum()
            heapq.heappush(heap, (float(to @ quadric[a] @ to) + short, a, b, stamp[a], stamp[b]))

    def turn(q):
        (ax, ay), (bx, by), (cx, cy) = q
        return (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)

    def normal(t):
        x, y, z = (p[group[c]] for c in t)
        n = np.cross(y - x, z - x)
        return n / max(np.linalg.norm(n), 1e-12)

    def moves(a, b):
        """Where each corner at a goes at b, or nothing if the paint or the joints would show it."""
        to = {}
        for i in around[a] & around[b]:
            here = next(c for c in faces[i] if group[c] == a)
            there = next(c for c in faces[i] if group[c] == b)
            if to.setdefault(here, there) != there:
                return None
        for i in around[a]:
            if not any(c in to for c in faces[i]):
                return None
        for c, d in to.items():
            if np.abs(share[c] - share[d]).sum() > 0.25:
                return None
            # On a seam, the far end of the seam and b must lie in line on the sheet.
            ends = {}
            for i in around[a]:
                if c in faces[i]:
                    for e in faces[i]:
                        if e != c:
                            ends[e] = ends.get(e, 0) + 1
            rim = [e for e, n in ends.items() if n == 1]
            if not rim:
                continue
            if d not in rim or len(rim) != 2:
                return None
            e = rim[0] if rim[1] == d else rim[1]
            along = spot[e] - spot[d]
            k = np.clip((spot[c] - spot[d]) @ along / max(along @ along, 1e-9), 0, 1)
            if np.linalg.norm(spot[d] + k * along - spot[c]) > SEAM_SLIP:
                return None
        return to

    for a in range(len(p)):
        offer(a)
    left, worst = len(np.unique(f)), 0
    while left > corners and heap:
        cost, a, b, sa, sb = heapq.heappop(heap)
        if stamp[a] != sa or stamp[b] != sb or not around[a]:
            continue
        ring = {c for i in around[a] for c in places(i)} - {a, b}
        shared = {c for i in around[a] & around[b] for c in places(i)} - {a, b}
        if ring & {c for i in around[b] for c in places(i)} != shared or len(shared) != 2:
            continue
        to = moves(a, b)
        if to is None:
            continue
        gone = around[a] & around[b]
        after = {i: tuple(to.get(c, c) for c in faces[i]) for i in around[a] - gone}
        if any(
            normal(faces[i]) @ normal(t) < 0.5 or turn(spot[list(faces[i])]) * turn(spot[list(t)]) <= 0
            for i, t in after.items()
        ):
            continue
        for i in gone:
            for c in places(i) - {a}:
                around[c].discard(i)
            del faces[i]
        for i, t in after.items():
            faces[i] = t
            around[b].add(i)
        around[a] = set()
        quadric[b] += quadric[a]
        worst = max(worst, cost)
        left -= len(to)
        for c in {b} | ring:
            stamp[c] += 1
        for c in sorted({b} | ring):
            offer(c)
    print("dearest collapse", round(worst, 4))
    mesh.f = np.array([faces[i] for i in sorted(faces)])
    return mesh.pick(slice(None))


# --- Movement -----------------------------------------------------------------


def about(axis, degrees, centre=(0, 0, 0)):
    """A turn about an axis, positive by the right-hand rule on (x, y, z) as numbers."""
    k = np.asarray(axis, float) / np.linalg.norm(axis)
    a = np.radians(degrees)
    c = np.array([[0, -k[2], k[1]], [k[2], 0, -k[0]], [-k[1], k[0], 0]])
    r = np.eye(3) + np.sin(a) * c + (1 - np.cos(a)) * c @ c
    return framed(r, np.asarray(centre) - r @ np.asarray(centre))


def framed(r, t):
    m = np.eye(4)
    m[:3, :3], m[:3, 3] = r, t
    return m


def shift(t):
    return framed(np.eye(3), t)


def at(m, p):
    return m[:3, :3] @ p + m[:3, 3]


def swing(a, b):
    """The smallest turn that lays direction a along b."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    axis = np.cross(a, b)
    size = np.linalg.norm(axis)
    return np.eye(3) if size < 1e-9 else about(axis, np.degrees(np.arctan2(size, a @ b)))[:3, :3]


# He sits on the Cavalry's saddle, aiming to the left of the horse's head.
SEATED = shift(SEAT) @ about((0, 0, 1), -AIM) @ shift(-WAIST)
S_L, S_R, E_R, N, G, NK = (at(SEATED, p) for p in (SHOULDER_L, SHOULDER_R, ELBOW_R, NOCKING, GRIP, NECK))
ALONG = (G - N) / np.linalg.norm(G - N)
SIDE = np.cross(ALONG, (0, 0, 1))
SLACK = 6.3  # from full draw to where the string stands straight


def rider(yaw=0, lean=0, lift=0, spread=0, cant=0, slack=0.0, hand=None, look=0, arrow=1.0, hold=1.0, let=0.0):
    """The rider's bones against how he rests, at full draw.

    yaw turns chest and bow further left; lean tips him along the aim; lift raises the bow arm and
    spread swings it out from the chest; cant tips the bow's top to his right. `hand` is where the
    right hand is when it has left the string by a share 1-hold, seen from the chest. `let` is how
    far the string ran forward without the hand.
    """
    chest = about((0, 0, 1), -yaw, SEAT) @ about(SIDE, -lean, SEAT)
    arm = about((0, 0, 1), -spread, S_L) @ about(SIDE, lift, S_L)
    # The forearm and bow tilt about the arrow, so the string keeps clear of the chest.
    bow = chest @ arm @ about(ALONG, -cant, G)
    s = at(chest, S_R)
    a, b = np.linalg.norm(E_R - S_R), np.linalg.norm(N - E_R)
    longest = (a + b) * 0.995
    if let == 0:
        # A string that stands straight is out of his reach: the hand that holds it keeps it back.
        from_s, run = at(bow, N) - s, bow[:3, :3] @ ALONG
        most = np.sqrt((from_s @ run) ** 2 - from_s @ from_s + longest**2) - from_s @ run
        slack -= hold * max(slack - most, 0)
    nock = bow @ shift(slack * ALONG)
    target = at(nock, N - let * ALONG)
    if hand is not None:
        target = hold * target + (1 - hold) * at(chest, hand)
    reach = target - s
    far = np.linalg.norm(reach)
    d = min(far, longest)
    target = s + reach * d / far  # as far as the arm goes, and what the hand holds goes no farther
    along = (a * a - b * b + d * d) / (2 * d)
    pole = chest[:3, :3] @ (E_R - S_R) + np.array([0, 0, -2.5]) * (1 - hold)
    pole = pole - (pole @ reach) * reach / far**2  # square to the reach, or the two halves of the arm come apart
    elbow = s + along * reach / far + np.sqrt(max(a * a - along**2, 0)) * pole / np.linalg.norm(pole)
    upper = swing(chest[:3, :3] @ (E_R - S_R), elbow - s) @ chest[:3, :3]
    lower = swing(upper @ (N - E_R), target - elbow) @ upper
    head = chest @ about((0, 0, 1), -look, NK)
    out = {
        CHEST: chest,
        HEAD: head,
        LEFT_ARM: chest @ arm,
        BOW: bow,
        RIGHT_ARM: framed(upper, s - upper @ S_R),
        RIGHT_HAND: framed(lower, elbow - lower @ E_R),
        NOCK: nock,
    }
    # An arrow away from the string follows the hand, and grows out of it.
    carried = framed(bow[:3, :3], target - bow[:3, :3] @ N)
    out[ARROW] = carried @ shift(N) @ np.diag([arrow, arrow, arrow, 1]) @ shift(-N)
    return out


REST = dict(yaw=0, lean=0, lift=0, spread=0, cant=0, slack=0.0, look=0, arrow=1.0, hold=1.0, let=0.0)
QUIVER_HAND = at(SEATED, np.array([-4.6, -3.6, 19.5]))
FULL = dict(REST, yaw=-24, lean=3, cant=26, lift=3)
KEYS = {
    # share of the strike: pose
    0.0: REST,
    0.13: FULL,
    0.345: dict(FULL, lean=4),
    0.36: dict(FULL, lean=2, slack=SLACK, let=SLACK, hold=0.75, arrow=0.0),
    0.42: dict(FULL, lean=-1, slack=SLACK, let=SLACK, hold=0.0, arrow=0.0, lift=1),
    0.56: dict(FULL, lean=2, slack=SLACK, hold=0.0, arrow=0.0, yaw=-14, lift=-12, cant=20),
    0.60: dict(FULL, lean=2, slack=SLACK, hold=0.0, arrow=0.15, yaw=-12, lift=-13, cant=18),
    0.76: dict(FULL, lean=1, slack=SLACK, hold=1.0, arrow=1.0, yaw=-8, lift=-12, cant=14),
    0.80: dict(FULL, lean=1, slack=SLACK, hold=1.0, arrow=1.0, yaw=-7, lift=-10, cant=12),
    0.97: REST,
    1.0: REST,
}
# Beside his face, well out from the shoulder: nearer to it the arm folds shut and the elbow flips over.
BACK_HAND = at(SEATED, np.array([-3.5, -2.0, 25.6]))


def strike(share):
    times = sorted(KEYS)
    j = min(np.searchsorted(times, share, side="right") - 1, len(times) - 2)
    t = (share - times[j]) / (times[j + 1] - times[j])
    t = t * t * (3 - 2 * t)
    a, b = KEYS[times[j]], KEYS[times[j + 1]]
    pose = {k: (1 - t) * a[k] + t * b[k] for k in REST}
    down = np.clip((share - 0.42) / 0.14, 0, 1)
    pose["hand"] = BACK_HAND + down * down * (3 - 2 * down) * (QUIVER_HAND - BACK_HAND)
    return rider(**pose)


DOCK, TAIL = np.array([0, -12.52, 24.9]), np.array([0, -15.22, 19.7])  # where the two bones of the tail hang
CARRY = dict(REST, yaw=8, lean=5, lift=-24, cant=30, slack=SLACK, look=-26)


def stance(cavalry):
    """How the horse stands: at full stretch, as in the painting, on its right hind hoof. The legs come from two moments of the gallop."""
    rows = np.tile(np.eye(4), (180, 32, 1, 1))
    rows[:, :, :3] = cavalry["poses"][:180]
    out = np.tile(np.eye(4), (32, 1, 1))
    for row, legs in ((17, range(6, 12)), (36, range(12, 18))):
        out[legs] = np.linalg.inv(rows[row, 1]) @ rows[row, legs]
    # The tail streams, and his chin is up.
    out[4] = about((1, 0, 0), -30, DOCK)
    out[5] = out[4] @ about((1, 0, 0), -14, TAIL)
    out[HEAD] = about((1, 0, 0), 12, NK)
    return out


def stand(mesh, stance):
    """Put a level into the stance. It is the pose in which the pack is stored."""
    share = mesh.h[:, 4:].astype(float) / 255
    bones = sum(stance[mesh.h[:, k]] * share[:, k, None, None] for k in range(4))
    p, n = mesh.v["p"].astype(float), mesh.v["n"][:, :3].astype(float)
    mesh.v["p"] = np.einsum("nij,nj->ni", bones[:, :3, :3], p) + bones[:, :3, 3]
    mesh.v["n"][:, :3] = unit_bytes(np.einsum("nij,nj->ni", bones[:, :3, :3], n))


def poses(cavalry, stance):
    rows = np.tile(np.eye(4), (180, 32, 1, 1))
    rows[:, :, :3] = cavalry["poses"]
    planted = [k for k in range(32) if k not in UPPER]
    for i in range(180):
        m = rows[i]
        if i == 0:
            m[:] = np.eye(4)
        elif i < MARCH.stop:
            m[REINS] = m[2]
            m[4:18] = m[4:18] @ np.linalg.inv(stance[4:18])  # the gallop itself is as it was
            bob = 0.8 * np.sin(4 * np.pi * (i - MARCH.start) / 60)
            for k, pose in rider(**dict(CARRY, lift=CARRY["lift"] + 1.5 * bob, lean=CARRY["lean"] + bob)).items():
                m[k] = m[HIPS] @ pose
        elif i < STRIKE.stop:
            share = (i - STRIKE.start) / 78
            m[planted] = np.eye(4)
            for k, pose in strike(share).items():
                m[k] = pose
        else:
            # The Cavalry's roll onto its left side. The bow comes round in front, clear of the ground.
            t = min((i - FALL.start) / 26, 1)
            t = t * t * (3 - 2 * t)
            limp = rider(yaw=-32 * t, lean=10 * t, lift=7 * t, cant=50 * t, slack=SLACK * t, look=12 * t, arrow=1 - t)
            m[REINS] = m[1]
            for k, pose in limp.items():
                m[k] = m[1] @ pose
    return rows[:, :, :3].astype("<f4")


# --- Clothes ------------------------------------------------------------------


def surface(rows, box, us, vs, closed_row=False):
    """Triangles over a grid of points (rows down, columns round), painted from a box of the sheet."""
    rows = np.asarray(rows, float)
    down, across = rows.shape[:2]
    v = np.zeros(down * across, CORNER)
    v["p"] = rows.reshape(-1, 3)
    x, y, w, h = box
    u, q = np.meshgrid(us, vs)
    spot = np.stack([x + 3 + u.ravel() * (w - 6), y + 3 + q.ravel() * (h - 6)], 1)
    v["uv"] = np.rint(spot / SHEET * 65535)
    j = np.arange(down * across).reshape(down, across)
    a, b, c, d = j[:-1, :-1].ravel(), j[:-1, 1:].ravel(), j[1:, :-1].ravel(), j[1:, 1:].ravel()
    f = np.concatenate([np.stack([a, b, c], 1), np.stack([b, d, c], 1)])
    p = v["p"].astype(float)
    n = np.cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]])
    keep = np.linalg.norm(n, axis=1) > 1e-6
    f, n = f[keep], n[keep]
    total = np.zeros((len(p), 3))
    for k in range(3):
        np.add.at(total, f[:, k], n)
    group = np.unique(p.round(4), axis=0, return_inverse=True)[1].ravel()
    shared = np.zeros((group.max() + 1, 3))
    np.add.at(shared, group, total)
    v["n"][:, :3] = unit_bytes(shared[group])
    v["n"][:, 3] = 118
    return Mesh(v, f, np.zeros((len(v), 8), "u1"))


def outward(mesh, centre):
    """Normals point away from the centre; triangles wind the other way in these axes."""
    away = mesh.v["p"] - np.asarray(centre)
    if (mesh.v["n"][:, :3] * away).sum() < 0:
        mesh.v["n"][:, :3] *= -1
    else:
        mesh.f = mesh.f[:, ::-1]
    return mesh


def tube(points, radius, sides, box, vs=(0.1, 0.9)):
    """A closed band of fur or leather along a ring of points."""
    points = np.asarray(points, float)
    around = np.linspace(0, 2 * np.pi, sides + 1)
    tangent = np.roll(points, -1, 0) - np.roll(points, 1, 0)
    tangent /= np.linalg.norm(tangent, axis=1, keepdims=True)
    centre = points.mean(0)
    out = points - centre
    out -= (out * tangent).sum(1, keepdims=True) * tangent
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    up = np.cross(tangent, out)
    r = np.broadcast_to(np.asarray(radius, float), (len(points), 2))
    ring = [points + np.cos(a) * r[:, :1] * out + np.sin(a) * r[:, 1:] * up for a in around]
    grid = np.array([np.vstack([k, k[:1]]) for k in ring])
    mesh = surface(grid, box, np.linspace(0, 1, len(points) + 1), np.linspace(*vs, sides + 1))
    near = np.vstack([points, points[:1]])
    away = (mesh.v["p"].reshape(grid.shape) - near).reshape(-1, 3)
    if (mesh.v["n"][:, :3] * away).sum() < 0:
        mesh.v["n"][:, :3] *= -1
    else:
        mesh.f = mesh.f[:, ::-1]
    return mesh


def hat(level):
    """A pointed felt cap with a deep fur brim, low over the ears and the back of the neck."""
    n = [12, 9, 7][level]
    a = np.linspace(0, 2 * np.pi, n + 1)
    # In the archer's own place he looks along +y.
    middle = np.array([1.25, -1.75, 0])
    profile = [(2.45, 29.4), (2.5, 30.5), (2.1, 31.8), (1.2, 33.1), (0.42, 34.0), (0.26, 34.8), (0.05, 35.5)]
    if level:
        profile = [profile[k] for k in ((0, 2, 3, 4, 6) if level == 1 else (0, 2, 4, 6))]
    rows = [middle + np.stack([r * np.sin(a), 1.12 * r * np.cos(a), np.full_like(a, z)], 1) for r, z in profile]
    crown = outward(
        surface(rows, FELT, np.linspace(0, 1, n + 1), [(35.5 - z) / 6.1 for _, z in profile]), middle + [0, 0, 30]
    )
    a = a[:-1]
    front = np.cos(a)
    drop = np.where(front > 0, 0, 1.5 * np.abs(front) ** 1.0) + 1.0 * np.abs(np.sin(a)) ** 3
    # Over the face the fur is turned up and lies close, or it would hide him from above.
    brow = np.maximum(front, 0)
    ring = middle + np.stack([2.7 * np.sin(a), (3.0 - 0.35 * brow) * np.cos(a), 30.45 - 0.62 * drop + 0.5 * brow], 1)
    thick = np.stack([0.62 - 0.14 * brow + 0.05 * np.cos(5 * a), 0.8 + 0.55 * drop - 0.1 * brow], 1)
    brim = tube(ring, thick, [5, 5, 4][level], FUR)
    return [m.held((6, 1)) for m in (crown, brim)]


def collar(level):
    a = np.linspace(0, 2 * np.pi, [10, 8, 6][level], endpoint=False)
    ring = np.array([1.5, -2.3, 25.75]) + np.stack([2.3 * np.sin(a), 2.5 * np.cos(a), 0.25 * np.cos(a)], 1)
    return tube(ring, (0.62, 0.7), [4, 4, 3][level], FUR).held((4, 1))


def cuff(bone, centre, axis, radius, level):
    """Fur round the end of a sleeve."""
    axis = np.asarray(axis, float) / np.linalg.norm(axis)
    x = np.cross(axis, (0, 0, 1))
    x /= np.linalg.norm(x)
    z = np.cross(x, axis)
    a = np.linspace(0, 2 * np.pi, [8, 6, 5][level], endpoint=False)
    ring = np.asarray(centre) + radius * (np.cos(a)[:, None] * x + np.sin(a)[:, None] * z)
    return tube(ring, (0.42, 0.55), 3, FUR).held((bone, 1))


def skirt(level, legs):
    """The riding coat below the belt, laid over whatever is under it."""
    n, m = [(20, 5), (14, 4), (10, 3)][level]
    a = np.linspace(0, 2 * np.pi, n + 1)
    centre = SEAT * [1, 1, 0]
    way = np.stack([np.sin(a), np.cos(a), 0 * a], 1)
    side = np.abs(np.sin(a))
    hem = 27.0 - 4.3 * side**1.6 + np.where(np.cos(a) < 0, 0.6 * np.cos(a) ** 2, 0)
    top = np.full(n + 1, 30.9)
    tri = legs.v["p"][legs.f].astype(float)
    grid = np.array([(i, j, 6 - i - j) for i in range(7) for j in range(7 - i)]) / 6
    under = np.einsum("gk,tkx->tgx", grid, tri).reshape(-1, 3) - centre
    angle = np.arctan2(under[:, 0], under[:, 1])
    reach = np.hypot(under[:, 0], under[:, 1])
    rows = []
    last = np.full(n + 1, 3.25)
    for s in np.linspace(0, 1, m):
        z = top + s * (hem - top)
        r = np.full(n + 1, 3.25 + 0.9 * s)
        for k in range(n):
            off = np.abs(np.angle(np.exp(1j * (angle - a[k]))))
            near = (off < 1.7 * np.pi / n) & (np.abs(under[:, 2] - z[k]) < 0.9)
            if near.any():
                r[k] = max(r[k], reach[near].max() + 0.4)
        r[-1] = r[0]
        # Cloth falls outward and never tucks back in.
        r = np.maximum(r, last)
        wide = np.append((np.roll(r[:-1], 1) + 2 * r[:-1] + np.roll(r[:-1], -1)) / 4, 0)
        wide[-1] = wide[0]
        r = np.maximum(r * 0.97, wide)
        last = r
        rows.append(centre + way * r[:, None] + np.stack([0 * z, 0 * z, z], 1))
    cloth = outward(surface(rows, CLOTH, np.linspace(0, 1, n + 1), np.linspace(0, 1, m)), centre + [0, 0, 27])
    edge = tube(rows[-1][:-1], (0.42, 0.55), 3, FUR)
    out = []
    for mesh in (cloth, edge):
        p = mesh.v["p"]
        # The sides lie on the thighs and move with them.
        thigh = np.clip((np.abs(p[:, 0] - centre[0]) - 3) / 4, 0, 0.6)
        mesh.h[:, 0], mesh.h[:, 1] = HIPS, np.where(p[:, 0] > 0, 23, 28)
        mesh.h[:, 5] = np.rint(255 * thigh)
        mesh.h[:, 4] = 255 - mesh.h[:, 5]
        out.append(mesh)
    return out


def lid(mesh, low, high, inset):
    """Close the open edges of a part whose middles lie in a box, so the coat isn't hollow under the arms."""
    group = np.unique(mesh.v["p"].round(3), axis=0, return_inverse=True)[1].ravel()
    f = group[mesh.f]
    way = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
    corner = np.concatenate([mesh.f[:, 0], mesh.f[:, 1], mesh.f[:, 2]])
    seen = {tuple(e) for e in way.tolist()}
    following = {}
    for (a, b), c in zip(way.tolist(), corner.tolist()):
        if (b, a) not in seen:
            following[a] = (b, c)
    out = []
    while following:
        a = start = min(following)
        loop = []
        while a in following:
            a, c = following.pop(a)
            loop.append(c)
            if a == start:
                break
        middle = mesh.v["p"][loop].mean(0)
        if len(loop) < 3 or not ((middle > low) & (middle < high)).all():
            continue
        v = mesh.v[loop + loop[:1]].copy()
        v["p"][-1] = middle + inset * (np.array([1.2, -2.3, 22]) - middle)
        n = len(loop)
        fan = np.array([(k, n, (k + 1) % n) for k in range(n)])
        v["n"][:, :3] = unit_bytes((middle - np.array([1.2, -2.3, 22]))[None])
        v["uv"] = np.rint(np.array([CLOTH[0] + 128, CLOTH[1] + 60]) / SHEET * 65535)
        h = mesh.h[loop + loop[:1]].copy()
        out.append(Mesh(v, fan, h))
    return out


# --- The joined piece -----------------------------------------------------------

RIDER_BONES = {4: CHEST, 5: HEAD, 6: HEAD, 7: LEFT_ARM, 8: BOW, 9: BOW, 13: RIGHT_ARM,
               14: RIGHT_HAND, 15: RIGHT_HAND, 19: BOW, 20: BOW, 21: BOW, 24: ARROW, 1: HIPS, 2: HIPS, 3: CHEST}  # fmt: skip


def rehang(mesh):
    """Hang a part of the archer on the mounted rider's bones."""
    total = np.zeros((len(mesh.v), 32))
    for k in range(4):
        for old, new in RIDER_BONES.items():
            s = mesh.h[:, k] == old
            half = 0.5 if old in (3, 5) else 1.0
            total[s, new] += half * mesh.h[s, 4 + k]
            if half < 1:
                total[s, HIPS if old == 3 else CHEST] += half * mesh.h[s, 4 + k]
    best = np.argsort(-total, axis=1, kind="stable")[:, :4]
    share = np.take_along_axis(total, best, 1)
    share = np.floor(255 * share / share.sum(1, keepdims=True))
    share[:, 0] += 255 - share.sum(1)
    mesh.h[:, :4] = np.where(share > 0, best, 0)
    mesh.h[:, 4:] = share
    return mesh


def resheet(mesh, level):
    """Point a part of the archer at its new place on the sheet."""
    (x, y, w, h), (X, Y, W, H) = ARCHER_SHEETS[level]
    spot = mesh.v["uv"] / 65535 * [1536, 1024]
    mesh.v["uv"] = np.rint((np.array([X, Y]) + (spot - [x, y]) * [W / w, H / h]) / SHEET * 65535)
    return mesh


def assemble(cavalry, archer, level):
    horse, legs, rider_parts, colours = [], [], [], {}
    tack = []
    for part in parts(cavalry, level):
        bones = set(main_bone(part.h).tolist())
        p = part.v["p"]
        if bones & {19, 20, 21, 22, 25, 26, 27, 30} or bones == {18}:
            continue  # the trooper above the saddle, and his sabre
        if bones <= {3, 31}:
            tack.append(part)
            continue
        kind = "horse"
        if bones & {23, 24, 28, 29} and len(part.f) > 50:
            kind = "legs"
        elif bones == {1} and p[:, 2].min() > 25 and np.ptp(p[:, 0]) > 8:
            kind = "roll"
        elif bones == {1} and np.ptp(p[:, 0]) > 12 and np.ptp(p[:, 2]) > 9:
            kind = "cloth"
        if 0 not in bones and kind in LIMITS and len(part.f) > 100 and level != 1:
            part = thin(part, round((LIMITS[kind] if level == 0 else 0.8) * len(part.f)))
        if kind in ("legs", "cloth"):
            legs.append(part)
        colours.setdefault(kind, []).append(part)
        horse.append(part)
    # The reins lie on the horse's neck, with their ends at the saddle.
    for part in tack:
        p = part.v["p"]
        back = np.clip((19 - p[:, 1]) / 13.6, 0, 1)
        side = np.where(p[:, 0].mean() > 0.7, 1, -1)
        p[:, 2] -= REIN_DROP * np.sin(np.pi / 2 * back) ** 2
        p[:, 0] += side * REIN_WIDE * np.sin(np.pi * back) + side * 0.5 * back
        part.h[:, :4][part.h[:, :4] == 31] = REINS
        horse.append(part)
        colours.setdefault("horse", []).append(part)

    for part in parts(archer, level):
        bones = set(main_bone(part.h).tolist())
        p = part.v["p"]
        if bones == {1} and np.ptp(p[:, 2]) > 10:
            kind = "quiver"
        elif bones <= {22, 23}:
            kind = "string"
        elif bones <= {19, 20, 21}:
            kind = "bow"
        elif bones == {24}:
            kind = "arrow"
        elif bones <= {5, 6} and p[:, 2].max() < 31.2:
            kind = "face"
        elif 6 in bones:
            continue  # the turban
        elif {2, 4} <= bones:
            kind = "coat"
        elif bones <= {4, 7, 8, 13, 14} and len(bones) > 1:
            kind = "sleeve"
        elif bones <= {8, 9, 14, 15}:
            kind = "hand"
        elif bones == {1} and np.ptp(p[:, 2]) < 2 and level == 0:
            kind = "stud"
        else:
            continue  # what lies below his belt
        if kind == "hand" and len(bones) == 1:
            continue
        if level == 0 and kind in LIMITS:
            part = thin(part, round(LIMITS[kind] * len(part.f)))
        resheet(part, level)
        colours.setdefault(kind, []).append(part)
        extra = []
        if kind == "coat":
            extra = lid(part, (-9, -12, 19), (9, 9, 25), 0.12)
        if kind == "string":
            nock = part.v["p"][:, 1] < 2
            tips = part.v["p"][~nock]
            part.v["p"][~nock] = GRIP + BOW_SCALE * (tips - GRIP)
            part.v["p"][nock, 1] += CLEAR
            part.h[:] = 0
            part.h[:, 0], part.h[:, 4] = np.where(nock, NOCK, BOW), 255
        elif kind == "quiver":
            part.moved(QUIVER).held((HIPS, 1))
            rider_parts.append(part)
            continue
        elif kind == "bow":
            part.moved(shift(GRIP) @ np.diag([BOW_SCALE] * 3 + [1]) @ shift(-GRIP)).held((BOW, 1))
        else:
            if kind == "arrow":
                part.v["p"][:, 1] += CLEAR
            rehang(part)
            for one in extra:
                rehang(one)
        rider_parts += [one.moved(SEATED) for one in [part, *extra]]

    clothes = [
        *hat(level),
        collar(level),
        cuff(8, (0.1, 10.1, 24.55), (-0.35, 1, 0.3), 1.55, level),
        cuff(14, (-2.6, -2.9, 25.6), (0.35, 1, -0.15), 1.3, level),
    ]
    clothes = [rehang(m).moved(SEATED) for m in clothes]
    return join(horse + rider_parts + clothes + skirt(level, join(legs))), colours


# The share of its triangles a part keeps on the fine level. The horse carries less detail than the trooper needed.
LIMITS = {"coat": 0.33, "face": 0.55, "sleeve": 0.7, "hand": 0.75, "quiver": 0.6, "horse": 0.76, "cloth": 0.4}
REIN_DROP, REIN_WIDE = 2.6, 0.9
# Where thinning the fine level stops, by its own count, which misses corners that go with a dropped triangle: 6,426 are
# left. This only tunes the shape. The ceilings are the Cavalry's counts, in parts.json, and `within_limits` holds to them.
THIN_TO = 6430
LOOKS = [0, *range(1, 61, 3), *range(61, 140, 3), *range(140, 180, 3)]  # the poses in which a hidden face is looked for
SMALL, DEAR = 200, 30  # parts with fewer triangles than this keep their shape better, by this factor
SEAM_SLIP = 4  # texels a paint seam may move
SHOOTING = [LEFT_ARM, BOW, RIGHT_ARM, RIGHT_HAND, NOCK, ARROW]  # his arms, bow, string and arrow
# On the right hip, its mouth forward and up.
QUIVER = (
    shift((-6.0, -2.6, 28.0))
    @ about((0, 1, 0), 12)
    @ about((1, 0, 0), 34)
    @ np.diag([0.85, 0.85, 0.85, 1])
    @ shift((2.75, 7.1, -11.6))
)


def lighten(mesh, moves):
    """Leave out what is never seen, then the flattest edges.

    The base, the arms, the bow, the head and the clothes made here keep their shape.
    """
    mesh = mesh.pick(~unseen(mesh, moves))
    x, y = (mesh.v["uv"] / 65535 * SHEET).T
    sewn = (x > CLOTH[0]) & (x < CLOTH[0] + CLOTH[2]) & (y > CLOTH[1])
    fixed = (np.isin(main_bone(mesh.h), [0, HEAD, *SHOOTING]) | sewn)[mesh.f].any(1)
    # Straps and bags are small and lie close on what is under them: a slight change would sink them into it.
    of = islands(mesh)
    dear = np.where(np.bincount(of)[of] < SMALL, DEAR, 1)
    return thin_seams(mesh, THIN_TO, fixed, dear)


def within_limits(mesh):
    """Stop before anything is written if the fine level costs more to draw than parts.json allows."""
    limits = json.loads(Path(__file__).with_name("parts.json").read_text())["limits"]
    for what, count, most in (
        ("corners", len(mesh.v), limits["fine_level_corners"]),
        ("triangles", len(mesh.f), limits["triangles"][0]),
    ):
        if count > most:
            raise SystemExit(f"The fine level has {count} {what}, and may have {most}.")


# --- Paint ----------------------------------------------------------------------


def cover(shape, meshes):
    """The part of the sheet some parts use, by a test at each texel's middle."""
    out = np.zeros(shape, bool)
    for mesh in meshes:
        spot = mesh.v["uv"] / 65535 * SHEET
        for t in spot[mesh.f]:
            low = np.maximum(np.floor(t.min(0)).astype(int) - 1, 0)
            high = np.minimum(np.ceil(t.max(0)).astype(int) + 2, SHEET)
            y, x = np.mgrid[low[1] : high[1], low[0] : high[0]] + 0.5
            (ax, ay), (bx, by), (cx, cy) = t
            # A part of one flat colour may use a single point of the sheet.
            out[low[1] : low[1] + 3, low[0] : low[0] + 3] = True
            area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
            if abs(area) < 1e-6:
                continue
            u = ((bx - x) * (cy - y) - (by - y) * (cx - x)) / area
            v = ((cx - x) * (ay - y) - (cy - y) * (ax - x)) / area
            out[low[1] : high[1], low[0] : high[0]] |= (u > -0.02) & (v > -0.02) & (u + v < 1.02)
    return out


def spread(label, steps):
    """Grow each label into the empty texels round it."""
    for _ in range(steps):
        grown = label.copy()
        for axis in (0, 1):
            for by in (1, -1):
                near = np.roll(label, by, axis)
                grown = np.where(grown == 0, near, grown)
        label = grown
    return label


def lightness(rgb):
    return rgb @ np.array([0.3, 0.59, 0.11])


def dye(rgb, colour, contrast=1.0):
    """Another colour, with the painted folds kept."""
    light = lightness(rgb)
    ratio = (light / max(light.mean(), 1)) ** contrast
    return np.array(colour) * np.clip(ratio, 0.35, 1.7)[:, None]


def noise(rng, shape, cells):
    small = rng.random((cells[1] + 1, cells[0]))
    small = np.hstack([small, small[:, :1]])
    y = np.linspace(0, cells[1] - 1e-6, shape[0])
    x = np.linspace(0, cells[0] - 1e-6, shape[1])
    i, j = y.astype(int), x.astype(int)
    s, t = y - i, x - j
    s, t = (s * s * (3 - 2 * s))[:, None], (t * t * (3 - 2 * t))[None]
    a = small[i][:, j] * (1 - t) + small[i][:, j + 1] * t
    b = small[i + 1][:, j] * (1 - t) + small[i + 1][:, j + 1] * t
    return a * (1 - s) + b * s


def swatches(sheet):
    rng = np.random.default_rng(3491)
    x, y, w, h = CLOTH
    fold = 0.62 + 0.5 * noise(rng, (h, w), (13, 2)) + 0.2 * noise(rng, (h, w), (40, 30))
    cloth = np.array(BLUE) * fold[:, :, None]
    down = (np.arange(h) / h)[:, None]
    band = (down > 0.72) & (down < 0.9)
    trim = np.array(OCHRE) * (0.75 + 0.4 * noise(rng, (h, w), (40, 24)))[:, :, None]
    cloth = np.where(band[:, :, None], trim, cloth)
    line = (np.abs(down - 0.72) < 0.012) | (np.abs(down - 0.9) < 0.012)
    cloth = np.where(line[:, :, None], np.array([44, 34, 26]), cloth)
    sheet[y : y + h, x : x + w] = cloth
    x, y, w, h = FUR
    tuft = noise(rng, (h, w), (44, 9)) * 0.5 + noise(rng, (h, w), (90, 40)) * 0.5
    sheet[y : y + h, x : x + w] = np.array(CREAM) * (0.55 + 0.75 * tuft)[:, :, None]
    x, y, w, h = FELT
    felt = np.array(BLUE) * (0.75 + 0.4 * noise(rng, (h, w), (24, 10)))[:, :, None]
    seam = np.abs((np.arange(w) / w * 4) % 1 - 0.5) < 0.05
    down = np.arange(h) / h
    felt = np.where((seam[None] & (down > 0.2)[:, None])[:, :, None], np.array(OCHRE) * 0.95, felt)
    felt[down < 0.16] = np.array(OCHRE) * 0.9
    sheet[y : y + h, x : x + w] = felt


def paint(cavalry, archer, colours):
    sheet = np.zeros((SHEET[1], SHEET[0], 3))
    sheet[:] = (90, 70, 52)
    source = cavalry["paint"].astype(float)
    for (x, y, w, h), (X, Y, W, H) in ARCHER_SHEETS:
        crop = Image.fromarray(archer["paint"][y : y + h, x : x + w])
        source = source.copy()
        source[Y : Y + H, X : X + W] = np.asarray(crop.resize((W, H), Image.Resampling.BOX) if W != w else crop)
    names = sorted(colours)
    label = np.zeros(sheet.shape[:2], int)
    for k, name in enumerate(names, 1):
        label[cover(label.shape, colours[name]) & (label == 0)] = k
    label = spread(label, 6)
    for k, name in enumerate(names, 1):
        here = label == k
        rgb = source[here]
        red, green, blue = rgb.T
        top, low = rgb.max(1), rgb.min(1)
        if name == "legs":
            # Loose tan breeches. The boots stay.
            cloth = (blue > red * 1.08) | ((red > 1.5 * green) & (np.abs(green - blue) < 0.3 * red) & (red > 90))
            rgb[cloth] = dye(rgb[cloth], (134, 106, 70), 0.35)
        elif name == "cloth":
            navy = blue > red * 1.02
            fleece = np.array(CREAM) * 0.86 * (0.8 + 0.4 * noise(np.random.default_rng(7), label.shape, (300, 260)))[here][:, None]
            edge = ~navy & (lightness(rgb) > 105)
            rgb[navy] = (fleece * np.clip(lightness(rgb) / 62, 0.6, 1.15)[:, None])[navy]
            rgb[edge] = dye(rgb[edge], (112, 70, 40))
        elif name == "roll":
            navy = blue > red * 1.02
            rgb[navy] = dye(rgb[navy], (146, 124, 90))
        elif name == "face":
            skin = (red > 1.2 * blue) & (lightness(rgb) > 60)
            rgb[skin] = np.minimum(rgb[skin] * [1.2, 1.24, 1.24], 235)
        elif name in ("coat", "sleeve"):
            scarlet = (red > 1.75 * green) & (green < 0.36 * top + 4) & (low < 90)
            rgb[scarlet] = dye(rgb[scarlet], BLUE, 0.75)
        sheet[here] = rgb
    swatches(sheet)
    return Image.fromarray(np.clip(np.rint(sheet), 0, 255).astype("u1"))


def main():
    cavalry, archer = pack("cavalry"), pack("composite-archer")
    shipped = Shipped("cavalry")
    shipped.bake()
    groomed(shipped)
    cavalry["paint"] = shipped.rgb
    still = stance(cavalry)
    meshes, colours = [], {}
    for level in range(3):
        mesh, used = assemble(cavalry, archer, level)
        stand(mesh, still)
        meshes.append(mesh)
        for name, some in used.items():
            colours.setdefault(name, []).extend(some)
    moves = poses(cavalry, still)
    meshes[0] = lighten(meshes[0], moves)
    within_limits(meshes[0])
    levels, corners, indices = [], 0, 0
    for mesh in meshes:
        levels.append({"corners": [corners, len(mesh.v)], "indices": [indices, mesh.f.size]})
        corners += len(mesh.v)
        indices += mesh.f.size
        print(len(mesh.f), "triangles,", len(mesh.v), "corners")
    p = meshes[0].v["p"]
    picture = io.BytesIO()
    paint(cavalry, archer, colours).save(picture, "WEBP", quality=86, method=6)
    files = {
        "mesh.v": b"".join(m.v.tobytes() for m in meshes),
        "mesh.i": b"".join(m.f.astype("<u2").tobytes() for m in meshes),
        "skin.v": b"".join(m.h.tobytes() for m in meshes),
        "poses.f32": moves.tobytes(),
        "paint.webp": picture.getvalue(),
    }
    old = cavalry["manifest"]
    clips = {name: dict(clip) for name, clip in old["clips"].items()}
    clips["strike"]["hit"] = 0.35
    manifest = {
        "base": dict(old["base"], rest=-1.4),
        "bones": 32,
        "clips": clips,
        "format": 1,
        "models": {
            "keshig": {
                "high": round(float(p[:, 2].max()), 3),
                "levels": levels,
                "radius": round(float(np.hypot(p[:, 0], p[:, 1]).max()), 3),
            }
        },
        "paint": {"quality": 86, "size": SHEET.tolist()},
        "poses": 180,
        "sha256": {name: hashlib.sha256(data).hexdigest() for name, data in files.items()},
    }
    PACK.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        (PACK / name).write_bytes(data)
    (PACK / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")
    print(sum(len(d) for d in files.values()), "bytes")


if __name__ == "__main__":
    main()
