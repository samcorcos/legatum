"""Classical city pieces. Use swatches of the original paint at both distances."""

import hashlib
import json

import numpy as np
from PIL import Image

from town_lots import CORNER


def furnish(folder, small):
    path = folder / "manifest.json"
    pack = json.loads(path.read_text())
    vertices = np.fromfile(folder / "mesh.v", CORNER)
    indices = np.fromfile(folder / "mesh.i", "<u2")
    # Limestone, sandstone, wood, olive leaves, vines and awning cloth.
    samples = [(789, 789), (901, 455), (274, 802), (408, 246), (956, 815)]
    sheet = np.array(Image.open(folder / "paint.webp").convert("RGB"))
    height, width = sheet.shape[:2]
    pixels = np.array([width, height]) / 65535
    stone, sand, wood, leaf, ochre = np.rint((np.array(samples) + 0.5) / pixels)
    # The town discs were cut away. Reuse their unused paint below the last
    # remaining lot. Keep each roof's two slopes and ridge at full resolution.
    water_y = 1300
    sheet[water_y - 12 : water_y + 12, 744:768] = [92, 143, 133]
    sheet[water_y - 12 : water_y + 12, 768:792] = [157, 198, 180]
    water, glint = np.rint(np.array([[756, water_y], [780, water_y]]) / pixels)

    # Copy each roof swatch twice for two tile colours.
    offsets = [(0, 160), (0, 340)]
    top = 720
    # Only the slopes and ridges are needed from the old picture.
    sheet[872:1270] = [168, 104, 75]
    patches = [(0, 344, 720, 770), (640, 725, 756, 786), (490, 625, 842, 862), (980, 1023, 720, 750)]
    for (dx, dy), tint in zip(offsets, [[0.8, 0.77, 0.83], [0.98, 1.09, 1.06]]):
        for lo, hi, a, b in patches:
            patch = sheet[a:b, lo:hi] * tint
            sheet[a + dy : b + dy, lo + dx : hi + dx] = np.clip(patch, 0, 255)

    def tiles(points, warm):
        xy = points["uv"] * pixels
        roof = (points["n"][:, 2] > 0) & (points["p"][:, 2] > 0.8) & (xy[:, 1] > top)
        assert all(any(lo <= x < hi and a <= y < b for lo, hi, a, b in patches) for x, y in xy[roof])
        points["uv"][roof] = np.rint((xy[roof] + offsets[warm]) / pixels)

    def mesh(name):
        for level in pack["models"][name]["levels"]:
            a, b = level["corners"]
            c, d = level["indices"]
            yield vertices[a : a + b], indices[c : c + d]

    meshes = {name: list(mesh(name)) for name in pack["models"]}

    # Vary the roof colour along a terrace.
    cottage = "more-05"
    for name in ("umber", "sunny"):
        levels = []
        for points, order in mesh(cottage):
            own = points.copy()
            tiles(own, name == "sunny")
            levels.append((own, order))
        meshes[name] = levels

    for name in ("more-02", "more-04", "more-06", "more-18"):
        for points, _ in mesh(name):
            tiles(points, name in ("more-04", "more-06"))
    Image.fromarray(sheet).save(folder / "paint.webp", quality=pack["paint"]["quality"], method=6)
    # The stone and plaster panels occupy a separate band above the roof tiles.
    plaster = ["town-13", "town-04", "town-16", "more-03", "more-06"]
    for name in plaster:
        for p, _ in mesh(name):
            y = p["uv"][:, 1]
            wall = (y > 8000) & (y < 30000)
            wall &= p["n"][:, 2] == 0
            p["uv"][wall] = stone
            p["n"][wall, 3] = np.minimum(127, p["n"][wall, 3].astype(int) + 22)

    def piece(name, draw):
        points, order = [], []

        def block(x, y, z, width, depth, height, paint, taper=1):
            # A low plinth, post or tapered crown, open underneath. The winding
            # looks clockwise from outside in the map's left-handed axes.
            base = np.array([[-1, -1], [1, -1], [1, 1], [-1, 1]]) * [width / 2, depth / 2]
            rings = np.vstack(
                [np.column_stack((base * s + [x, y], np.full(4, h))) for s, h in [(1, z), (taper, z + height)]]
            )
            for j in range(5):
                k = (j + 1) % 4
                face = rings[[j, k, k + 4, j + 4] if j < 4 else [4, 5, 6, 7]]
                normal = np.cross(face[1] - face[0], face[3] - face[0])
                n = np.rint(normal * 127 / np.linalg.norm(normal))
                a = len(points)
                order.extend([a, a + 2, a + 1, a, a + 3, a + 2])
                for k, pos in enumerate(face):
                    # The hall and colonnade use the original cottage tiles.
                    texture = paint[k] if paint.ndim == 2 else paint
                    if name == "town-16" and paint.ndim == 2 and j in (0, 2):
                        texture = stone  # stone pediments on the hall
                    points.append((pos, [*n, 83 if pos[2] <= 0 else 124], texture, [0] * 4))

        draw(block)
        meshes[name] = [(np.array(points, CORNER), np.array(order, "<u2"))]

    def basin():
        # Eight faces, a bevelled lip and a shallow pool. Give the water
        # more gloss than the limestone, with a pale reflection on one side.
        points, order = [], []
        ring = np.arange(8) * np.pi / 4 + np.pi / 8
        xy = np.column_stack((np.cos(ring), np.sin(ring)))
        for j in range(8):
            a, b = xy[j], xy[(j + 1) % 8]
            for r, z, s, h, color in [
                (1.9, -0.2, 1.9, 0.65, sand),
                (1.9, 0.65, 2.08, 0.9, stone),
                (2.08, 0.9, 1.62, 0.9, stone),
                (1.62, 0.9, 1.62, 0.76, stone),
            ]:
                face = np.array([[*(a * r), z], [*(b * r), z], [*(b * s), h], [*(a * s), h]])
                normal = np.cross(face[1] - face[0], face[3] - face[0])
                n = np.rint(normal * 127 / np.linalg.norm(normal))
                k = len(points)
                order.extend([k, k + 2, k + 1, k, k + 3, k + 2])
                for pos in face:
                    points.append((pos, [*n, 123], color, [0] * 4))
            k = len(points)
            order.extend([k, k + 2, k + 1])
            for v in [a, b, np.zeros(2)]:
                paint = glint if v[1] < -0.8 else water
                points.append(([*v * 1.62, 0.76], [0, 0, 127, 127], paint, [0, 206, 0, 0]))
        meshes["spring"] = [(np.array(points, CORNER), np.array(order, "<u2"))]

    def hall(block):
        def b(x, y, z, w, d, h, *paint):
            block(x, y - 1.1, z, w, d, h, *paint)

        # The hall stands on either side of the square. A recessed cella
        # leaves the whole colonnade visible from both directions.
        for j in range(3):
            b(0, 1.1, -0.15 + 0.28 * j, 5.24 - 0.34 * j, 6.31 - 0.34 * j, 0.28, stone if j != 1 else sand)
        b(0, 1.1, 0.69, 2.38, 3.8, 2.32, sand)
        b(0, 3.03, 0.69, 1.18, 0.16, 1.94, wood)
        b(0, 3.10, 2.63, 1.54, 0.21, 0.23, stone)
        for x in [-1.97, 1.97]:
            for y in [-1.42, 0.26, 1.94, 3.62]:
                b(x, y, 0.69, 0.52, 0.52, 2.1, stone, 0.83)
                b(x, y, 2.79, 0.61, 0.61, 0.22, stone)
            b(x * 0.61, 1.1, 0.69, 0.14, 1.08, 1.83, wood)
        for y in [-1.42, 3.62]:
            for x in [-0.66, 0.66]:
                b(x, y, 0.69, 0.48, 0.48, 2.32, stone, 0.84)
        b(0, 1.1, 3.01, 4.61, 5.68, 0.34, stone)
        roof = np.rint(np.array([[649, 765], [681, 765], [681, 778], [649, 778]]) / pixels)
        b(0, 1.1, 3.35, 4.8, 5.84, 1.03, roof, [0.025, 1.0])

    # Reuse the arbour from the smaller town with colours from this sheet.
    vines = []
    original = json.loads((small / "manifest.json").read_text())
    body = np.fromfile(small / "mesh.v", CORNER)
    faces = np.fromfile(small / "mesh.i", "<u2")
    for level in original["models"]["town-06"]["levels"]:
        a, b = level["corners"]
        c, d = level["indices"]
        points, order = body[a : a + b], faces[c : c + d]
        own = points.copy()
        # The two packs have different paint sheets.
        own["uv"] = np.where((own["uv"][:, 1] > 42000)[:, None], wood, leaf)
        if len(order) > 6:
            # Keep the timber frame and the upper foliage of each vine.
            triangles = order.reshape(-1, 3)
            z = own["p"][triangles, 2]
            keep = (z.max(axis=1) < 1.58) | (z.max(axis=1) > 1.85)
            used, order = np.unique(triangles[keep].ravel(), return_inverse=True)
            own = own[used]
            order = order.astype("<u2")
        else:
            own["uv"] = leaf
        own["p"] *= [1.32, 0.91, 1.0]
        vines.append((own, order))
    meshes["vines"] = vines
    for name, source, scale in [("cypress", "town-12", 1.65), ("olive", "less-01", 1.47)]:
        levels = []
        for points, order in mesh(source):
            own = points.copy()
            own["p"] *= scale
            levels.append((own, order))
        if name == "olive":
            crown, order = levels[-1]
            far, order = meshes["cypress"][-1]
            own = far.copy()
            own["p"] *= np.ptp(crown["p"], axis=0) / np.ptp(far["p"], axis=0)
            levels.append((own, order))
        meshes[name] = levels

    def portico(b):
        b(0, 0, -0.2, 10, 2.5, 0.55, sand)
        for x in [-4.35, -2.175, 0, 2.175, 4.35]:
            b(x, 0.6, 0.35, 0.62, 0.62, 2.65, stone, 0.82)
        b(0, -0.88, 0.35, 9.5, 0.4, 2.65, sand)
        b(0, 0, 3, 10, 2.5, 0.42, stone)
        roof = np.rint(np.array([[649, 765], [681, 765], [681, 778], [649, 778]]) / pixels)
        b(0, 0, 3.42, 10.3, 2.8, 0.83, roof, 0.65)

    def market(b):
        b(0, 0, -0.2, 3.4, 1.5, 1.2, wood)
        for x in [-1.4, 1.4]:
            b(x, -0.5, 0.95, 0.24, 0.24, 1.55, wood)
        for x, paint in zip([-1.2, 0, 1.2], [ochre, stone, ochre]):
            b(x, 0, 2.5, 1.2, 2.4, 0.5, paint, 0.9)

    basin()
    piece("portico", portico)
    piece("market", market)

    # Keep both levels of every
    # placed lot, the alternate roofs, the square pieces and the Walls.
    # Record the original median before dropping the unplaced lots.
    sizes = sorted(
        (
            4
            * lot["half"][0]
            * lot["half"][1]
            * round(float(max(level[0]["p"][:, 2].max() for level in meshes[lot["model"]])), 3)
        )
        ** (1 / 3)
        for lot in pack["lots"]
        if lot["house"]
    )
    # Convert the hall from the original town scale to the city scale.
    median = sizes[len(sizes) // 2]
    name = "town-16"
    piece(name, hall)
    unit = median / 3.2926246551466556
    for points, _ in meshes[name]:
        points["p"] *= unit
    next(lot for lot in pack["lots"] if lot["model"] == name)["half"] = [2.62 * unit, 3.155 * unit]
    lots = {"town-01", "town-04", "town-13", "town-16", "town-17", "town-20", "town-21"}
    lots.update(f"more-{n:02}" for n in (0, 2, 3, 4, 5, 6, 14, 15, 18))
    pack["lots"] = [lot for lot in pack["lots"] if lot["model"] in lots]
    pack["lots"][0]["median"] = median
    keep = lots | {"wall", "gate", "umber", "sunny", "vines", "olive", "cypress", "spring"}
    keep.update(["portico", "market"])
    pack["models"] = {}
    v, i = [], []

    for name, levels in meshes.items():
        if name not in keep:
            continue
        rows = []
        for points, order in levels:
            rows.append({"corners": [sum(map(len, v)), len(points)], "indices": [sum(map(len, i)), len(order)]})
            v.append(points)
            i.append(order)
        x, y, z = np.concatenate([p["p"] for p, _ in levels]).T
        pack["models"][name] = dict(
            high=round(float(z.max()), 3), radius=round(float(np.hypot(x, y).max()), 3), levels=rows
        )

    np.concatenate(v).tofile(folder / "mesh.v")
    np.concatenate(i).tofile(folder / "mesh.i")
    pack["sha256"] = {n: hashlib.sha256((folder / n).read_bytes()).hexdigest() for n in pack["sha256"]}
    path.write_text(json.dumps(pack, sort_keys=True) + "\n")
