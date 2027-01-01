"""Build the Classical gate and two sets of work in progress from the original town packs.
Called by packs.py after the lots are cut. Coordinates follow Walls::bend.
"""

import copy, json, math, struct, hashlib
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[4] / "assets/tabletop"
END = 20.5 * math.pi / 6
CORNER = np.dtype("3f4,4i1,2u2,4u1")
# Two existing gate packs store the same wall faces at different positions.
STONE = {"ancient-town": (609, 533), "classical-city": (508, 440)}


def face(points, normal, paint, shade=1.0):
    start = len(verts)
    x0, y0, width, height = swatches[paint]
    # Stone courses run parallel to the walk. Use the same density on the jambs.
    across = math.dist(points[0], points[1])
    rise = math.dist(points[0], points[3])
    width = min(width, across * 18)
    height = min(height, rise * 15)
    for (s, o, z), (du, dv) in zip(points, [(0, 1), (1, 1), (1, 0), (0, 0)]):
        a = s / 20.5
        c, b = math.cos(a), math.sin(a)
        x, y = (20.5 + o) * c, (20.5 + o) * b
        ns, no, nz = normal
        n = [round(127 * q) for q in (no * c - ns * b, ns * c + no * b, nz)]
        ao = round(shade * (118 if z > 1 else 77 + max(0, z) * 41))
        uv = [
            round(val * 65535 / size)
            for val, size in zip((x0 + du * width, y0 + dv * height), image.size)
        ]
        verts.append(struct.pack("<3f4b2H4B", x, y, z, *n, ao, *uv, 0, 0, 0, 0))
    indices.extend([start, start + 1, start + 2, start, start + 2, start + 3])


def block(a, b, w, lo, hi, paint, top=None, offset=0.0, ends=True, shade=1.0):
    def row(z):
        return [
            (a, offset - w, z),
            (b, offset - w, z),
            (b, offset + w, z),
            (a, offset + w, z),
        ]

    bot = row(lo)
    lid = row(hi)
    for k, n in enumerate([(0, -1, 0), (1, 0, 0), (0, 1, 0), (-1, 0, 0)]):
        if not ends and k % 2:
            continue
        j = (k + 1) % 4
        face([bot[k], bot[j], lid[j], lid[k]], n, paint, shade)
    face(lid, (0, 0, 1), top or paint, shade)


def gate(v, t, far):
    # Keep every corner and index of the old side except the span and its piers.
    s = np.arctan2(v["f0"][:, 1], v["f0"][:, 0]) * 20.5
    keep = t[(s[t].min(1) > 2.8) | (s[t].max(1) < -2.8)]
    used, remap = np.unique(keep, return_inverse=True)
    verts.extend(row.tobytes() for row in v[used])
    indices.extend(remap.flatten().tolist())
    for sign in (-1, 1):
        a, b = sorted([sign * 1.94, sign * 3.59])
        block(a, b, 0.98, -0.245, 3.88, "stone", "top", offset=0.22)
        if not far:
            block(a - 0.05, b + 0.05, 1.0, 3.59, 3.91, "top", offset=0.22)
            for x in (a + 0.24, b - 0.24):
                block(x - 0.22, x + 0.22, 0.89, 3.9, 4.24, "stone", "top", offset=0.22)
            # Shadow in the slit, on the outside of the tower.
            x = (a + b) / 2
            face(
                [
                    (x + 0.12, 1.21, 1.93),
                    (x - 0.12, 1.21, 1.93),
                    (x - 0.12, 1.21, 2.95),
                    (x + 0.12, 1.21, 2.95),
                ],
                (0, 1, 0),
                "stone",
                0.24,
            )
    steps = 4 if far else 7
    for k in range(steps):
        a, b = [math.pi * i / steps for i in [k, k + 1]]
        x, y = [-1.95 * math.cos(t) for t in (a, b)]
        z, w = [2.84 + 0.69 * math.sin(t) for t in (a, b)]
        for sign in (-1, 1):
            o = sign * 0.78
            q = [(x, o, z), (y, o, w), (y, o, 3.79), (x, o, 3.79)]
            face(
                q if sign < 0 else q[::-1], (0, sign, 0), "stone", 1 if k % 2 else 0.86
            )
        face(
            [(x, 0.78, z), (y, 0.78, w), (y, -0.78, w), (x, -0.78, z)],
            (0, 0, -1),
            "stone",
            0.47,
        )
    face(
        [
            (-1.95, -0.78, 3.79),
            (1.95, -0.78, 3.79),
            (1.95, 0.78, 3.79),
            (-1.95, 0.78, 3.79),
        ],
        (0, 0, 1),
        "top",
    )


def footing(material, far, opening):
    # The centre stays clear of the scaffolds even before a road arrives.
    # A road changes only the footing in that opening.
    for a, b in [(-END, -6), (-6, -2.2), (2.2, 6), (6, END)] + (
        [] if opening else [(-2.2, 2.2)]
    ):
        block(
            a,
            b,
            0.47,
            -0.245,
            0.34,
            material,
            "edge",
            ends=opening and (a == 2.2 or b == -2.2),
            shade=0.88,
        )
    block(-END - 0.81, -END + 0.81, 0.82, -0.245, 0.66, material, "edge")
    if not far:
        block(-END - 0.64, -END + 0.64, 0.66, 0.66, 0.81, material, "top", shade=0.9)


def scaffold(material, key, far):

    sign = -1 if key == "b" else 1

    def run(a, b):
        return sorted([sign * a, sign * b])

    # Step down from the walk to the first courses still going in.
    a, b = run(3.2, 8.48)
    block(a, b, 0.49, 0.28, 1.91, material, "edge")
    block(a, b, 0.15, 1.91, 2.18, material, "top", offset=0.34)
    block(*run(8.48, 9.34), 0.47, 0.31, 1.22, material, "edge")
    if not far:
        for i in range(6):
            block(
                *run(3.21 + i * 0.87, 4.04 + i * 0.87),
                0.31,
                1.909,
                1.954,
                material,
                "top",
                offset=-0.15,
                shade=0.92 + 0.04 * (i % 3),
            )
        for i in range(4):
            block(
                *run(3.6 + i * 1.35, 3.8 + i * 1.35),
                0.14,
                1.34,
                1.53,
                "wood",
                offset=0.54,
            )
    # A high trestle, the plank floor, a guard rail and diagonal braces.
    deck = 2.43 if key == "b" else 2.65
    a, b = run(2.83, 9.02)
    posts = [a, (a + b) / 2, b]
    for j, t in enumerate(posts):
        block(
            t - 0.135,
            t + 0.135,
            0.14,
            -0.245,
            4.48 - 0.18 * (j % 2),
            "fresh",
            "cut",
            offset=1.28,
        )
        if not far:
            block(
                t - 0.16, t + 0.16, 0.17, deck - 0.46, deck - 0.29, "wood", offset=1.28
            )
            block(t - 0.11, t + 0.11, 0.11, -0.245, deck, "fresh", offset=0.68)
            block(
                t - 0.14,
                t + 0.14,
                0.7,
                deck - 0.29,
                deck - 0.13,
                "wood",
                "fresh",
                offset=1.0,
            )
    block(a - 0.3, b + 0.3, 0.52, deck - 0.15, deck, "wood", "fresh", offset=0.97)
    block(a - 0.16, b + 0.16, 0.11, 3.68, 3.92, "fresh", "cut", offset=1.41)
    for i, (l, r) in enumerate(zip(posts, posts[1:])):
        z, w = (0.17, deck - 0.12) if i == 0 else (deck - 0.12, 0.17)
        for o in (1.45, 1.33):
            q = [(l, o, z), (r, o, w), (r, o, w + 0.24), (l, o, z + 0.24)]
            face(q[::-1] if o > 1.4 else q, (0, 1 if o > 1.4 else -1, 0), "fresh")
    # A short stack beside one end of the scaffold, on the low course.
    for j in range(2):
        block(*run(2.22 + j * 0.48, 2.66 + j * 0.48), 0.37, 0.34, 0.69, "stack", "cut")
    block(*run(2.46, 2.91), 0.37, 0.69, 1.02, "stack", "cut")


def build(src):
    global verts, indices, swatches, image
    name = src.name.removeprefix("town-")
    data = json.loads((src / "manifest.json").read_text())
    models = data["models"]
    image = Image.open(src / "paint.webp").convert("RGB")
    if name == "walls":
        # The blank space in the first row holds the two existing materials.
        mud = Image.open(ROOT / "town-ancient/paint.webp")
        stone = Image.open(src.parent / "town-classical-city/paint.webp")
        image.paste(mud.crop((280, 553, 400, 609)), (452, 12))
        image.paste(stone.crop((507, 439, 587, 468)), (600, 24))
        swatches = {
            "mud": (459, 15, 104, 50),
            "stone": (602, 25, 76, 27),
            "wood": (165, 132, 88, 22),
            "fresh": (460, 71, 100, 10),
            "cut": (590, 71, 85, 10),
            "stack": (303, 181, 96, 16),
            "edge": (160, 161, 96, 19),
            "top": (307, 163, 85, 14),
        }
        grain = np.array(image.crop((160, 133, 285, 145)), dtype=float)
        for x, tint in [(457, [236, 196, 131]), (586, [251, 224, 175])]:
            plank = (grain - grain.mean((0, 1))) * 0.57 + tint
            image.paste(Image.fromarray(plank.clip(0, 255).astype("uint8")), (x, 70))
        image.save(src / "paint.webp", lossless=True, quality=100, method=6)
    else:
        x, y = STONE[name]
        swatches = {"stone": (x, y, 76, 27), "top": (x + 82, y, 76, 27)}

    V, I = [(src / f).read_bytes() for f in ("mesh.v", "mesh.i")]
    outV, outI = bytearray(), bytearray()
    if name == "walls":
        for material in ("mud", "stone"):
            for suffix in ("", "-gate"):
                models["begun-" + material + suffix] = copy.deepcopy(
                    models["begun-gate" if suffix else "begun-a"]
                )
            for key in ("b", "c"):
                models["scaffold-" + material + "-" + key] = copy.deepcopy(
                    models["begun-" + key]
                )
    for model, desc in models.items():
        change = model == "gate" or model.startswith(
            ("begun-mud", "begun-stone", "scaffold-")
        )
        for idx, l in enumerate(desc["levels"]):
            a, n = l["corners"]
            b, m = l["indices"]
            vs = V[a * 24 : (a + n) * 24]
            ix = I[b * 2 : (b + m) * 2]
            if change:
                verts = []
                indices = []
                if model == "gate":
                    gate(
                        np.frombuffer(vs, CORNER),
                        np.frombuffer(ix, "<u2").reshape(-1, 3),
                        idx > 0,
                    )
                elif model.startswith("scaffold-"):
                    scaffold(*model.split("-")[1:], idx > 0)
                else:
                    footing(model.split("-")[1], idx > 0, model.endswith("-gate"))
                vs = b"".join(verts)
                ix = np.array(indices, dtype="<u2").tobytes()
                assert len(indices) <= m, (name, model, len(indices) // 3, m // 3)
                pos = np.frombuffer(vs, CORNER)["f0"]
                if not idx:
                    desc.update(
                        high=float(pos[:, 2].max()),
                        radius=float(np.linalg.norm(pos[:, :2], axis=1).max()),
                    )

            l.update(
                corners=[len(outV) // 24, len(vs) // 24],
                indices=[len(outI) // 2, len(ix) // 2],
            )
            outV.extend(vs)
            outI.extend(ix)
    for f, buf in [("mesh.v", outV), ("mesh.i", outI)]:
        (src / f).write_bytes(buf)
    if "sha256" in data:
        for f in data["sha256"]:
            data["sha256"][f] = hashlib.sha256((src / f).read_bytes()).hexdigest()
    (src / "manifest.json").write_text(json.dumps(data, sort_keys=True) + "\n")
