"""Small furnishings for Medieval squares, using colours from the existing atlas."""
import hashlib
import json

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from town_lots import CORNER


def roofs(folder, pack):
    """Paint the roof faces once, so fire and soot never change intact roofs."""
    vertices = np.fromfile(folder / "mesh.v", CORNER)
    indices = np.fromfile(folder / "mesh.i", "<u2")
    path = folder / "paint.webp"
    image = Image.open(path).convert("RGB")
    pixels = np.array(image, dtype=np.float32)
    for church in (False, True):
        mask = Image.new("L", image.size)
        draw = ImageDraw.Draw(mask)
        for lot in pack["lots"]:
            name = lot["model"]
            if not lot["house"] or (name == "town-27") != church:
                continue
            for level in pack["models"][name]["levels"]:
                first, count = level["indices"]
                base, _ = level["corners"]
                faces = vertices[base + indices[first:first + count].reshape(-1, 3)]
                for face in faces:
                    if not church and (face["p"][:, 2].mean() < 1.5 or face["n"][0, 2] < 53):
                        continue
                    points = face["uv"] * np.array(image.size) / 65535
                    draw.polygon([tuple(point) for point in points], fill=255)
        # Pad the edges for bilinear sampling. Preserve the painted grain.
        selected = np.asarray(mask.filter(ImageFilter.MaxFilter(3))) > 0
        rgb = pixels[selected]
        slate = rgb[:, 2] > 0.88 * rgb[:, 0]
        rgb *= 1.48 if church else 1.14
        rgb[slate] = np.minimum(rgb[slate], [192, 195, 199] if church else [133, 140, 146])
        pixels[selected] = rgb
    Image.fromarray(pixels.clip(0, 255).astype("uint8")).save(path, quality=pack["paint"]["quality"])


def furnish(folder, village):
    manifest = folder / "manifest.json"
    pack = json.loads(manifest.read_text())
    roofs(folder, pack)
    # Centres of swatches of wood, stone, tile and linen on a 64 by 64 grid.
    wood, stone, red, cloth = (46, 27), (52, 8), (5, 39), (44, 2)
    vertices, indices = [], []

    def block(x, y, z, width, depth, height, paint):
        centre = np.array([x, y, z])
        size = np.array([width, depth, height])
        uv = np.array(paint) * 1024 + 512
        for axis in range(3):
            for side in (-1, 1):
                normal = np.eye(3)[axis] * side
                start = len(vertices)
                for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                    point = centre + size * np.roll([side, side * a, b], axis) / 2
                    vertices.append((point, [*np.rint(normal * 127), 127], uv, [0] * 4))
                indices.extend(start + i for i in (0, 1, 2, 0, 2, 3))

    def save(name):
        points = np.array(vertices, dtype=CORNER)
        level = {}
        for file, key, data in (("mesh.v", "corners", points), ("mesh.i", "indices", np.array(indices, "<u2"))):
            path = folder / file
            level[key] = [path.stat().st_size // data.itemsize, len(data)]
            with path.open("ab") as out:
                data.tofile(out)
        x, y, z = points["p"].T
        pack["models"][name] = dict(high=float(z.max()), radius=float(np.hypot(x, y).max()), levels=[level])
        pack["lots"].append({"model": name, "part": "square", "house": False, "from": 0,
                             "half": [float(abs(x).max()), float(abs(y).max())]})
        vertices.clear()
        indices.clear()

    block(0, 0, .28, 1.36, .72, .8, wood)
    for side in (-1, 1):
        block(side * .63, 0, 1, .09, .09, 1, wood)
    for i in range(-2, 3):
        block(.32 * i, 0, 1.48, .32, 1.15, .12, red if i % 2 == 0 else cloth)
    save("stall")
    for s in (-1, 1):
        block(.43 * s, 0, .3, .18, 1.04, .84, stone)
        block(0, .43 * s, .3, .68, .18, .84, stone)
        block(.43 * s, 0, 1, .1, .1, 1.2, wood)
    block(0, 0, 1.52, 1.2, .14, .14, wood)
    save("well")
    block(0, 0, .26, 2.4, .26, .76, stone)
    block(0, 0, .68, 2.44, .31, .1, red)
    save("yard-wall")
    gardens(folder, pack, village)
    for name in ("mesh.i", "mesh.v", "paint.webp"):
        pack["sha256"][name] = hashlib.sha256((folder / name).read_bytes()).hexdigest()
    manifest.write_text(json.dumps(pack, sort_keys=True) + "\n")


def gardens(folder, pack, village):
    """Keep the original village trees in the shared atlas."""
    old = json.loads((village / "manifest.json").read_text())
    width, height = pack["paint"]["size"]
    old_width, strip = old["paint"]["size"]
    assert width == old_width
    atlas = Image.new("RGB", (width, height + strip))
    atlas.paste(Image.open(folder / "paint.webp"))
    atlas.paste(Image.open(village / "paint.webp"), (0, height))
    atlas.save(folder / "paint.webp", quality=pack["paint"]["quality"])
    pack["paint"]["size"] = atlas.size

    vertices = np.fromfile(folder / "mesh.v", CORNER)
    indices = np.fromfile(folder / "mesh.i", "<u2")
    source = np.fromfile(village / "mesh.v", CORNER)
    faces = np.fromfile(village / "mesh.i", "<u2")
    share = height / (height + strip)
    vertices["uv"][:, 1] = np.rint(vertices["uv"][:, 1] * share)
    source["uv"][:, 1] = np.rint(65535 * share + source["uv"][:, 1] * (1 - share))

    # Raise the steeple without changing the footprint reserved for the church.
    church = pack["models"]["town-27"]
    for level in church["levels"]:
        start, size = level["corners"]
        z = vertices["p"][start:start + size, 2]
        z += 0.45 * np.maximum(0, z - 6)
    church["high"] += 0.45 * (church["high"] - 6)

    for name in ("less-00", "less-05"):
        model = old["models"][name]
        for level in model["levels"]:
            start, size = level["corners"]
            first, count = level["indices"]
            level["corners"][0] = len(vertices)
            level["indices"][0] = len(indices)
            vertices = np.concatenate((vertices, source[start:start + size]))
            indices = np.concatenate((indices, faces[first:first + count]))
        key = "village-" + name
        pack["models"][key] = model
        lot = next(lot for lot in old["lots"] if lot["model"] == name)
        lot.update(model=key, part="yard")
        pack["lots"].append(lot)
    vertices.tofile(folder / "mesh.v")
    indices.tofile(folder / "mesh.i")
