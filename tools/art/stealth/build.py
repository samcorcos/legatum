"""Repair the two stealth aircraft packs. Run from the repository root with Python and NumPy.

The original generator is unavailable, so this reads the shipped packs from a pinned
commit and replaces only the canopies, intakes, exhausts and pin. The airframes, stone,
paint and clips stay as they were. `parts.json` holds what was measured from the paintings.
"""

import hashlib
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "jet-bomber"))
from build import CORNER, lathe, stand, uv  # noqa: E402

SOURCE = "01150493eb5a4fc9da59de1613c6392e9f54dcd4"
PACKS = Path("assets/tabletop")
# Swatches both sheets share, by the middle of each 64-pixel square.
GLAZING, AIRFRAME, LIP = (32, 32), (96, 96), (32, 160)
RECESS = (736, 144)  # the stone's black ring, the darkest paint on the sheet
# Fighter only: the canopy, and the bare metal round its openings.
GOLD, METAL = (224, 160), (416, 160)
GLOSS = 215


class Parts:
    """Flat faces, each kept inside one swatch of the sheet."""

    def __init__(self):
        self.corners, self.faces = [], []

    def face(self, points, out, swatch, open_=1.0, gloss=45):
        """`out` is any direction on the outer side. `open_` is how much sky the face sees."""
        p = np.asarray(points, float)
        normal = np.cross(p, np.roll(p, -1, 0)).sum(0)
        normal /= np.linalg.norm(normal)
        if normal @ out < 0:
            p, normal = p[::-1], -normal
        c = np.zeros(len(p), CORNER)
        c["p"] = p
        c["n"][:, :3] = np.rint(127 * normal)
        c["n"][:, 3] = round(125 * open_)
        flat = np.clip(4 * (p - p.mean(0)) @ np.array([[1, 0], [0, 1], [0.7, 0.7]]), -24, 24)
        if swatch == RECESS:
            flat[:] = 0
        c["uv"] = uv(swatch[0] + flat[:, 0], swatch[1] + flat[:, 1])
        c["extra"][:, 1] = gloss
        at = sum(map(len, self.corners))
        self.corners.append(c)
        # The source pack uses clockwise front faces.
        self.faces += [(at, at + i + 1, at + i) for i in range(1, len(p) - 1)]

    def framed(self, points, out, swatch, frame, edge, **look):
        """A pane inside a thin frame, in one plane."""
        p = np.asarray(points, float)
        middle = p.mean(0)
        q = p + (middle - p) * (edge / np.linalg.norm(middle - p, axis=1))[:, None]
        for i in range(len(p)):
            j = (i + 1) % len(p)
            if np.linalg.norm(p[i] - p[j]) > 0.05:
                self.face([p[i], p[j], q[j], q[i]], out, frame)
        self.face(q, out, swatch, **look)

    def opening(self, front, back, depth, near, lip=0.2, skin=AIRFRAME, rim=LIP):
        """A hollow duct: outer sides from `back`, sunk in the airframe, to the mouth at
        `front`, a pale lip round the mouth and a dark inside. The far copy closes the
        mouth with one dark face just behind the lip."""
        front, back = np.asarray(front, float), np.asarray(back, float)
        middle, inward = front.mean(0), back.mean(0) - front.mean(0)
        inner = front + (middle - front) * (
            lip / np.linalg.norm(middle - front, axis=1)
        )[:, None]
        floor = inner + inward / np.linalg.norm(inward) * (depth if near else 0.03)
        for i in range(len(front)):
            j = (i + 1) % len(front)
            side = (front[i] + front[j]) / 2 - middle
            self.face([front[i], front[j], back[j], back[i]], side, skin)
            self.face([front[i], front[j], inner[j], inner[i]], -inward, rim)
            if near:
                self.face([inner[i], inner[j], floor[j], floor[i]], -side, RECESS, 0.25, 0)
        self.face(floor, -inward, RECESS, 0.0, 0)

    def both(self, make):
        for side in (1, -1):
            make(lambda *p, side=side: np.array(p, float) * (side, 1, 1))


def fighter(parts, near):
    # Canopy sections from the nose back: y, half width and height of the sill, then of the roof.
    sill = [(13.0, 0.3, 23.95), (10.5, 1.58, 24.0), (10.25, 1.6, 24.02), (7.2, 1.3, 24.35), (5.6, 0.7, 24.75)]
    roof = [(12.7, 0.14, 24.25), (10.4, 0.72, 25.42), (10.15, 0.74, 25.46), (7.2, 0.6, 25.36), (5.4, 0.4, 24.95)]
    glass = [True, False, True, False]
    for i, gold in enumerate(glass):
        look = dict(swatch=GOLD, open_=0.8, gloss=GLOSS) if gold else dict(swatch=GLAZING if i == 1 else AIRFRAME)

        def section(at):
            s = [at(w, y, z) for y, w, z in sill[i : i + 2]]
            r = [at(w, y, z) for y, w, z in roof[i : i + 2]]
            out = at(1, 0, 0.5)
            parts.face([s[0], s[1], r[1], r[0]], out, **look)
            # A thin dark sill runs down into the spine.
            skirt = [p + at(0.16, 0, -0.45) for p in s]
            parts.face([skirt[0], skirt[1], s[1], s[0]], out, GLAZING)

        parts.both(section)
        (y0, w0, z0), (y1, w1, z1) = roof[i : i + 2]
        parts.face([(-w0, y0, z0), (w0, y0, z0), (w1, y1, z1), (-w1, y1, z1)], (0, 0, 1), **look)
    (y, w, z), (b, v, h) = sill[0], roof[0]
    parts.face([(-w - 0.1, y + 0.3, z - 0.3), (w + 0.1, y + 0.3, z - 0.3), (v, b, h), (-v, b, h)], (0, 1, 1), GLAZING)

    def side(at):
        # Swept cheek inlet beside and below the cockpit, on the line of the wing root.
        parts.opening(
            [at(1.85, 9.7, 23.75), at(4.0, 7.8, 23.7), at(4.75, 6.8, 22.8), at(4.0, 7.5, 21.45), at(1.85, 9.4, 21.65)],
            [at(2.4, 2.2, 24.3), at(4.0, 2.2, 24.1), at(5.2, 2.2, 22.8), at(3.9, 2.2, 21.4), at(2.4, 2.2, 21.1)],
            0.12, near, 0.28, LIP, METAL,
        )
        # Small dark notch on the shoulder behind it.
        parts.opening(
            [at(1.9, 2.6, 25.05), at(3.1, 1.9, 24.82), at(1.9, 0.9, 25.05)],
            [at(1.6, 3.0, 24.75), at(3.6, 1.8, 24.35), at(1.6, 0.5, 24.8)],
            0.15, near, 0.18, rim=METAL,
        )
        # Flat rectangular nozzle between the fins. The lower lip reaches further back.
        parts.opening(
            [at(0.2, -16.45, 23.75), at(2.1, -16.45, 23.7), at(2.2, -17.35, 22.0), at(0.2, -17.35, 22.0)],
            [at(0.3, -11.5, 24.05), at(2.7, -11.5, 23.75), at(2.7, -11.5, 21.9), at(0.3, -11.5, 21.7)],
            0.5, near, 0.32, LIP, METAL,
        )

    parts.both(side)


def bomber(parts, near):
    # The cabin sits in the front of the hump: y, half width and height of the sill, then of the roof.
    sill = [(9.2, 0.5, 23.35), (8.0, 1.2, 23.5), (6.6, 1.68, 23.7), (5.2, 1.7, 23.8)]
    roof = [(8.9, 0.22, 23.75), (7.8, 0.62, 24.4), (6.6, 0.9, 24.58), (5.2, 1.0, 24.3)]

    def side(at):
        s = [at(w, y, z) for y, w, z in sill]
        r = [at(w, y, z) for y, w, z in roof]
        out = at(1, 0, 1)
        dark = dict(open_=0.6, gloss=GLOSS)
        for i in range(2):
            parts.framed([s[i], s[i + 1], r[i + 1], r[i]], out, GLAZING, LIP, 0.16, **dark)
        parts.face([s[2], s[3], r[3], r[2]], out, AIRFRAME)
        for a, b in zip(s, s[1:]):
            parts.face([a + at(0.12, 0, -0.5), b + at(0.12, 0, -0.5), b, a], at(1, 0, 0), AIRFRAME)
        # Half the windscreen, then half the roof back to the spine.
        ridge = [at(0, y, z + 0.06) for y, _, z in roof]
        parts.framed([r[0], r[1], ridge[1], ridge[0]], (0, 1, 1), GLAZING, LIP, 0.1, **dark)
        parts.face([r[1], r[2], ridge[2], ridge[1]], (0, 0, 1), AIRFRAME)
        parts.face([r[2], r[3], ridge[3], ridge[2]], (0, 0, 1), AIRFRAME)
        parts.face([s[0] + at(0, 0.2, -0.4), s[0], r[0], ridge[0], at(0, 9.5, 23.3)], (0, 1, 0.5), AIRFRAME)
        # Angular intake set into the wing beside the hump.
        parts.opening(
            [at(2.3, 0.9, 24.15), at(4.3, 0.9, 24.05), at(4.3, 4.0, 23.8), at(2.5, 3.0, 24.22)],
            [at(1.7, -0.6, 23.3), at(4.9, 0.2, 23.4), at(4.8, 4.5, 23.0), at(1.9, 4.6, 23.5)],
            0.1, near, 0.2,
        )
        # Shallow exhaust slot in the wing behind it.
        parts.opening(
            [at(2.4, -1.3, 23.4), at(4.0, -1.3, 23.4), at(3.8, -2.7, 23.14), at(2.6, -2.7, 23.14)],
            [at(2.2, -0.9, 23.1), at(4.2, -0.9, 23.1), at(4.0, -3.0, 22.85), at(2.4, -3.0, 22.85)],
            0.1, near, 0.1,
        )

    parts.both(side)


def edge_strip(v, faces, strips):
    """Move the bomber's own rear strips out to its sawtooth trailing edge."""
    # The wing comes first in both levels.
    x, y, z = v["p"][faces[(faces < 310).all(1)]].astype(float).transpose(2, 0, 1)
    part = v[strips]
    rear = part["uv"][:, 1] > 128 * 128  # the large panels use the sheet's middle row
    spots = part["p"][rear].astype(float)
    outline = np.array([(0, -6.15), (2.52, -3.8), (4.94, -6.16), (9.03, -3.15), (9.18, -6.65), (15.79, -10.3)])
    edge = np.interp(np.abs(spots[:, 0]) * 0.999, *outline.T)
    column = np.round(np.abs(spots[:, 0]), 1)
    front = np.array([spots[i, 1] > spots[column == column[i], 1].mean() for i in range(len(spots))])
    spots[:, 1] = edge + np.where(front, 0.65, 0.05)
    for s in spots:
        # Height of the wing's upper skin here, by the triangles that lie over the spot.
        px, py = s[0] * 0.999, s[1]
        area = (x[:, 1] - x[:, 0]) * (y[:, 2] - y[:, 0]) - (x[:, 2] - x[:, 0]) * (y[:, 1] - y[:, 0])
        with np.errstate(all="ignore"):
            b = ((px - x[:, 0]) * (y[:, 2] - y[:, 0]) - (x[:, 2] - x[:, 0]) * (py - y[:, 0])) / area
            c = ((x[:, 1] - x[:, 0]) * (py - y[:, 0]) - (px - x[:, 0]) * (y[:, 1] - y[:, 0])) / area
            height = (1 - b - c) * z[:, 0] + b * z[:, 1] + c * z[:, 2]
            over = (b >= -1e-6) & (c >= -1e-6) & (b + c <= 1 + 1e-6)
        s[2] = height[over].max() + 0.05
    p = part["p"]
    p[rear] = spots
    part["p"] = p


def support(near):
    """The Jet Bomber's stand. The far copy keeps every other side and four of its rings."""
    v, faces = stand()
    if not near:
        v = v.reshape(8, 10)[[0, 2, 4, 7], ::2].ravel()
        faces = lathe([(0, 0, i, 1, 1, 0, 0) for i in range(4)], 5, False)[1]
    # Keep the foot on the stone and the tip inside the aircraft as it falls.
    weights = np.zeros((len(v), 8), "u1")
    h = v["p"][:, 2]
    weights[:, 1] = 1
    weights[:, 5] = np.rint(255 * (h - h.min()) / np.ptp(h))
    weights[:, 4] = 255 - weights[:, 5]
    return v, faces, weights


# What each level of the original packs drops, by corner, and the strips to move.
AIRCRAFT = {
    "stealth-fighter": (
        fighter,
        [
            [(690, 930), (954, 1374), (1398, 1978), (2507, 2523)],
            [(690, 1746), (1818, 1890), (1926, 2058), (2323, 2339)],
        ],
        None,
    ),
    "stealth-bomber": (
        bomber,
        [[(566, 1374), (1903, 1919)], [(510, 1086), (1182, 1458), (1723, 1739)]],
        [slice(310, 374), slice(1086, 1182)],
    ),
}


def rebuild(name, v, faces, skin, near):
    make, drops, strips = AIRCRAFT[name]
    if strips:
        edge_strip(v, faces, strips[0 if near else 1])
    keep = np.ones(len(v), bool)
    for a, b in drops[0 if near else 1]:
        keep[a:b] = False
    parts = Parts()
    make(parts, near)
    body = np.zeros((sum(map(len, parts.corners)), 8), "u1")
    body[:, 0], body[:, 4] = 1, 255
    faces = np.cumsum(keep)[faces[keep[faces].all(axis=1)]] - 1
    v, skin = v[keep], skin[keep]
    for part, tris, weights in [
        (np.concatenate(parts.corners), np.array(parts.faces), body),
        support(near),
    ]:
        faces = np.vstack([faces, tris + len(v)])
        v = np.concatenate([v, part])
        skin = np.vstack([skin, weights])
    return v, faces.astype("<u2"), skin


def main():
    for name in AIRCRAFT:
        pack = PACKS / f"unit-{name}"

        def source(file):
            return subprocess.check_output(["git", "show", f"{SOURCE}:{pack}/{file}"])

        manifest = json.loads(source("manifest.json"))
        corners = np.frombuffer(source("mesh.v"), CORNER)
        indices = np.frombuffer(source("mesh.i"), "<u2")
        skin = np.frombuffer(source("skin.v"), "u1").reshape(-1, 8)
        out = {file: bytearray() for file in ("mesh.v", "mesh.i", "skin.v")}
        for level in manifest["models"][name]["levels"]:
            (a, n), (b, m) = level["corners"], level["indices"]
            v, f, s = rebuild(
                name, corners[a : a + n].copy(), indices[b : b + m].reshape(-1, 3), skin[a : a + n], a == 0
            )
            level["corners"] = [len(out["mesh.v"]) // CORNER.itemsize, len(v)]
            level["indices"] = [len(out["mesh.i"]) // 2, f.size]
            for file, data in zip(out, (v, f, s)):
                out[file].extend(data.tobytes())
        for file, data in out.items():
            (pack / file).write_bytes(data)
            manifest["sha256"][file] = hashlib.sha256(data).hexdigest()
        (pack / "manifest.json").write_text(json.dumps(manifest, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
