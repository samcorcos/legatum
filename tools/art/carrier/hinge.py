"""Does the carrier's base stay still, and does its ramp meet the hull? Plain Python, so CI needs nothing installed.

It finds the ramp and the hinge rod in the finished mesh by their shape, moves them as the
skin and poses say, and measures the real distance at both ends in every pose. A ramp that
is moved, twisted or fixed to another bone fails.
"""

import math
import struct

WIDE = (6.1, 6.35)  # both run the full width of the opening
SILL = (3.1104, -13.2624, 6.228)  # the hull floor's rear corners, at +x and -x
HULL, RAMP = 1, 4  # the bones they hang on
INSIDE = 0.02  # how far the rod's middle may stand outside the ramp's side


def sub(a, b):
    return [p - q for p, q in zip(a, b)]


def dot(a, b):
    return sum(p * q for p, q in zip(a, b))


def to_segment(p, a, b):
    ab = sub(b, a)
    t = max(0, min(1, dot(sub(p, a), ab) / (dot(ab, ab) or 1)))
    return math.dist(p, [q + t * d for q, d in zip(a, ab)])


def to_triangle(p, a, b, c):
    """The distance from a point to a triangle."""
    edge = min(to_segment(p, a, b), to_segment(p, b, c), to_segment(p, c, a))
    u, v, w = sub(b, a), sub(c, a), sub(p, a)
    uu, uv, vv, wu, wv = dot(u, u), dot(u, v), dot(v, v), dot(w, u), dot(w, v)
    flat = uu * vv - uv * uv
    if flat < 1e-12:
        return edge
    s, t = (vv * wu - uv * wv) / flat, (uu * wv - uv * wu) / flat
    if s < 0 or t < 0 or s + t > 1:
        return edge
    return min(edge, math.dist(p, [q + s * d + t * e for q, d, e in zip(a, u, v)]))


def pieces(points, faces):
    """The corners of each joined-up piece."""
    first, up = {}, []
    for k, p in enumerate(points):
        up.append(first.setdefault(tuple(round(c, 3) for c in p), k))

    def top(k):
        while up[k] != k:
            up[k] = up[up[k]]
            k = up[k]
        return k

    for a, b, c in faces:
        up[top(a)] = up[top(b)] = top(c)
    out = {}
    for k in range(len(points)):
        out.setdefault(top(k), []).append(k)
    return list(out.values())


def check(manifest, data):
    """`data` maps file names to bytes. Returns the worst distances of each copy, or raises AssertionError."""
    bones = manifest["bones"]
    flat = struct.unpack(f"<{len(data['poses.f32']) // 4}f", data["poses.f32"])
    wide = bones * 12
    rows = [flat[k : k + wide] for k in range(0, len(flat), wide)]
    assert len(rows) == manifest["poses"]
    assert all(row[:12] == (1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0) for row in rows), "the base moves"
    diameter = 2 * manifest["base"]["radius"]
    strike = manifest["clips"]["strike"]
    firing = range(strike["first"], strike["first"] + strike["count"])
    report = []
    for copy, level in enumerate(manifest["models"]["carrier"]["levels"]):
        a, n = level["corners"]
        b, m = level["indices"]
        points = [struct.unpack_from("<3f", data["mesh.v"], 24 * k) for k in range(a, a + n)]
        skin = [data["skin.v"][8 * k : 8 * k + 8] for k in range(a, a + n)]
        order = struct.unpack_from(f"<{m}H", data["mesh.i"], 2 * b)
        faces = [order[k : k + 3] for k in range(0, m, 3)]
        ramps, rods, stones = [], [], []
        for piece in pieces(points, faces):
            x, y, z = (max(c) - min(c) for c in zip(*(points[k] for k in piece)))
            if abs(x - diameter) < 0.02 and abs(y - diameter) < 0.02:
                stones.append(piece)
            if WIDE[0] < x < WIDE[1]:
                if 4 < y < 6:
                    ramps.append(piece)
                elif y < 1 and z < 1:
                    rods.append(piece)
        assert len(stones) == 1, f"copy {copy}: expected one connected round base"
        assert all(skin[k][0] == 0 and skin[k][4] == 255 for k in stones[0]), f"copy {copy}: part of the base moves with the vehicle"
        assert len(ramps) == 1 and len(rods) == 1, f"copy {copy}: {len(ramps)} ramps and {len(rods)} hinge rods"
        ramp, rod = set(ramps[0]), rods[0]
        sills = [[k for k, p in enumerate(points) if math.dist(p, (s * SILL[0], *SILL[1:])) < 0.02] for s in (1, -1)]
        assert all(sills), f"copy {copy}: no hull floor at the hinge"
        for k in [*ramp, *rod, *sills[0], *sills[1]]:
            held = {bone for bone, share in zip(skin[k][:4], skin[k][4:]) if share}
            own = RAMP if k in ramp else HULL
            assert held == {own}, f"copy {copy}: a corner of the ramp, hinge or sill hangs on bones {held}, not on {own}"

        def end(piece, side):
            far = max(side * points[k][0] for k in piece)
            return {k for k in piece if side * points[k][0] > far - 0.01}

        ends = []
        for side, sill in zip((1, -1), sills):
            ring = sorted(end(rod, side))
            rim = end(ramp, side)
            sheet = [f for f in faces if rim.issuperset(f)]
            assert sheet, f"copy {copy}: the ramp has no side"
            ends.append((ring, sheet, sill[0]))
        worst = [0.0, 0.0]
        for number, row in enumerate(rows):

            def at(k):
                out = [0.0] * 3
                for bone, share in zip(skin[k][:4], skin[k][4:]):
                    for r in range(3 if share else 0):
                        q = row[12 * bone + 4 * r : 12 * bone + 4 * r + 4]
                        out[r] += share / 255 * (dot(q, points[k]) + q[3])
                return out

            if number in firing:
                # Either edge of the bevel can be lowest as the pitch changes.
                clearance = min(at(k)[2] for k in ramp) - manifest["base"]["high"]
                assert abs(clearance) < 0.001, f"copy {copy}, pose {number}: ramp toe {clearance:+.3f} above the stone"
            for ring, sheet, sill in ends:
                places = {tuple(round(c, 4) for c in at(k)) for k in ring}
                middle = [sum(c) / len(places) for c in zip(*places)]
                radius = max(math.dist(middle, p) for p in places)
                gap = min(to_triangle(middle, *(at(k) for k in f)) for f in sheet)
                assert gap <= INSIDE, f"copy {copy}, pose {number}: the ramp stands {gap:.3f} off its hinge"
                reach = math.dist(middle, at(sill))
                assert reach < radius, f"copy {copy}, pose {number}: the hinge stands {reach - radius:.3f} off the hull"
                worst = [max(worst[0], gap), max(worst[1], reach / radius)]
        report.append(worst)
    return report
