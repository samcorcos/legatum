"""Do the wheeled machines have the sizes of the real ones? Plain Python, so CI needs nothing installed.

It measures the finished pack, each copy by itself, as the game draws it, against the table beside the machine's builder. Every
size in the table has to be measured and within 5%, every part has to be there, and the table has to name its sources.
"""

import math
import struct

STONE = 2.772
OFF = 0.05


def turn(row, bone, p):
    m = row[12 * bone:12 * bone + 12]
    return [m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3] for r in range(3)]


def copies(manifest, data, scale):
    """Each copy's corners in metres from the ground, by the bone that holds them: at rest, then on the road."""
    wide = manifest["bones"] * 48
    road = struct.unpack_from(f"<{wide // 4}f", data["poses.f32"], wide * manifest["clips"]["march"]["first"])

    def metres(p):
        return (p[0] / scale, p[1] / scale, (p[2] - STONE) / scale)

    for level in next(iter(manifest["models"].values()))["levels"]:
        a, _ = level["corners"]
        b, m = level["indices"]
        rest, driven = {}, {}
        for k in sorted(set(struct.unpack_from(f"<{m}H", data["mesh.i"], 2 * b))):
            p, skin = struct.unpack_from("<3f", data["mesh.v"], 24 * (a + k)), data["skin.v"][8 * (a + k):8 * (a + k) + 8]
            bone = skin[max(range(4), key=lambda j: skin[4 + j])]
            rest.setdefault(bone, []).append(metres(p))
            driven.setdefault(bone, []).append(metres(turn(road, bone, p)))
        yield rest, driven, road


def low(points, axis):
    return min(p[axis] for p in points)


def high(points, axis):
    return max(p[axis] for p in points)


def span(points, axis):
    return high(points, axis) - low(points, axis)


def middle(points, axis):
    return (high(points, axis) + low(points, axis)) / 2


def tyre(points):
    """Its width without the hub, which may stand out."""
    y, z, r = middle(points, 1), middle(points, 2), span(points, 2) / 2
    return span([p for p in points if math.hypot(p[1] - y, p[2] - z) > 0.75 * r], 0)


def carrier(rest, driven, road, scale):
    hull, tower, ramp, wheels = rest[1], rest.get(2, []), rest.get(4, []), [rest.get(k, []) for k in range(36, 44)]
    if not all((*wheels, tower, ramp)):
        return {}, {"wheels": sum(map(bool, wheels)), "turrets": int(bool(tower)), "ramps": int(bool(ramp))}
    axles = [middle(w, 1) for w in wheels[::2]]
    outside = [p for k in (1, 2, 3, 4, *range(36, 44)) for p in driven[k]]
    ring = [p for p in tower if p[2] < low(tower, 2) + 0.08]
    sizes = {
        "overall length": span(outside, 1), "width": span(hull, 0), "roof": high([p for p in hull if abs(p[0]) < 0.8], 2), "height over turret": high(tower, 2),
        "first to second axle": axles[0] - axles[1], "second to third axle": axles[1] - axles[2], "third to fourth axle": axles[2] - axles[3],
        "nose ahead of first axle": high(hull, 1) - axles[0], "turret behind first axle": axles[0] - middle(ring, 1),
        "wheel": span(wheels[0], 2), "tyre width": tyre(wheels[0]), "ramp width": span(ramp, 0)}
    return sizes, {"wheels": 8, "turrets": 1, "ramps": 1, "soldiers": sum(bool(rest.get(k)) for k in (8, 23))}


def rockets(rest, driven, road, scale):
    truck, tubes, wheels = rest[1], rest[2], [rest.get(k, []) for k in range(13, 19)]
    if not all(wheels):
        return {}, {"wheels": sum(map(bool, wheels))}
    front, mid, rear = (middle(w, 1) for w in wheels[::2])
    # The tubes lie lower on the road. What stayed where it was as they turned is the pivot: (1 - turn) pivot = move.
    a, b = ([road[12 * k + j] for j in (5, 6, 7, 9, 10, 11)] for k in (1, 2))
    c, s = a[0] * b[0] + a[3] * b[3], a[0] * b[1] + a[3] * b[4]
    y, z = b[2] - a[2], b[5] - a[5]
    y, z = a[0] * y + a[3] * z, a[1] * y + a[4] * z
    whole = 2 * (1 - c)
    pivot = (((1 - c) * y + s * z) / whole / scale, (((1 - c) * z - s * y) / whole - STONE) / scale)
    # Along the tubes from the pivot. Every mouth has one corner in its middle, a little way in.
    lean = math.radians(33)
    along = [(p[0], (p[1] - pivot[0]) * math.cos(lean) + (p[2] - pivot[1]) * math.sin(lean), (p[2] - pivot[1]) * math.cos(lean) - (p[1] - pivot[0]) * math.sin(lean)) for p in tubes]
    front_end = high(along, 1)
    mouths = set()
    for i in range(10):
        for j in range(4):
            x, up = (i - 4.5) * 0.163, 0.2 + 0.172 * j
            if any(abs(p[0] - x) < 0.01 and abs(p[2] - up) < 0.01 and 0.05 < front_end - p[1] < 0.25 for p in along):
                mouths.add((i, j))
    # Behind the cab nothing but the spare wheel reaches this high, just under the cab's roof.
    spare = [p for p in truck if 1.5 < front - p[1] < 2.1 and p[2] > 2.3]
    cab = [p for p in truck if p[2] > 2.59 and abs(p[0]) < 0.95]
    nose = [p for p in truck if abs(p[0]) < 0.6 and p[2] > 1.55]
    # Measure the complete launcher in travel order, including the projecting hub caps and mirrors.
    outside = [p for bone, points in driven.items() if bone != 0 for p in points]
    sizes = {
        "length": span(truck, 1), "width": span(outside, 0), "road height": high(driven[2], 2), "cab roof": high([p for p in truck if abs(p[0]) < 0.8], 2),
        "front to middle axle": front - mid, "middle to rear axle": mid - rear, "track": 2 * middle([p for p in wheels[0] if abs(p[2] - 0.63) > 0.5], 0),
        "wheel": span(wheels[0], 2), "tyre width": tyre(wheels[0]), "tube length": span(along, 1), "launcher pivot behind front axle": front - pivot[0],
        "launcher pivot height": pivot[1], "cab back behind front axle": front - low(cab, 1), "nose ahead of front axle": high(nose, 1) - front}
    return sizes, {"tubes": len(mouths), "wheels": 6, "spare wheels": int(bool(spare))}


MEASURE = {"carrier": (carrier, 4.32), "rockets": (rockets, 4.9)}


def check(name, table, manifest, data):
    """`data` maps file names to bytes. Returns the sizes of each copy, or raises AssertionError."""
    links = table["sources"]
    assert len(set(links)) >= 2 and all(s.startswith("https://") for s in links), f"{name}: name two sources or more"
    measure, scale = MEASURE[name]
    out = []
    for number, copy in enumerate(copies(manifest, data, scale)):
        sizes, counts = measure(*copy, scale)
        # A part that is missing can't be measured; one in the wrong place is named by its size.
        assert sizes, f"copy {number}: it has {counts}, not {table['counts']}"
        assert set(sizes) == set(table["metres"]), f"{name}: the table and what is measured differ in {sorted(set(sizes) ^ set(table['metres']))}"
        for k, real in table["metres"].items():
            assert abs(sizes[k] / real - 1) <= OFF, f"copy {number}: {k} is {sizes[k]:.2f} m, in reality {real} m"
        assert counts == table["counts"], f"copy {number}: it has {counts}, not {table['counts']}"
        out.append(sizes)
    return out


def report(name, table, manifest, data):
    for number, sizes in enumerate(check(name, table, manifest, data)):
        print(f"copy {number}: " + ", ".join(f"{k} {v:.2f} ({v / table['metres'][k] - 1:+.1%})" for k, v in sizes.items()))
