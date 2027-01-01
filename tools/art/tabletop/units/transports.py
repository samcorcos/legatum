"""Small coastal transports. Run python3 tools/art/tabletop/units/transports.py.

The 1730 cargo hoy, National Maritime Museum, Greenwich
https://prints.rmg.co.uk/products/a-passenger-or-cargo-vessel-hoy-1730-d4070-1
US Navy, Beans, Bullets, and Black Oil, landing craft, mechanized
https://www.history.navy.mil/research/library/online-reading-room/title-list-alphabetically/b/beans-bullets-black-oil.html
"""

import json
import sys
import tempfile
import numpy as np
from PIL import Image
from pathlib import Path

sys.dont_write_bytecode = True
import boat
from pack import CORNER, SKIN, pack

ROOT = boat.ROOT / "assets/tabletop"
CUTTER = ROOT / "unit-ship"
WOOD, DARK, DECK, CLOTH, PAINT, STEEL, EDGE, GLASS = [(i % 3 * 256 + 5, i // 3 * 128 + 5, 246, 118) for i in range(8)]


def palette(modern):
    rng = np.random.default_rng(4729)
    sheet = np.zeros((512, 768, 3), float)
    for i, tone in enumerate(
        [
            (159, 93, 49),
            (67, 45, 37),
            (211, 159, 93),
            (255, 239, 191),
            (255, 255, 255),
            (112, 132, 133),
            (185, 196, 183),
            (31, 44, 49),
        ]
    ):
        y, x = np.mgrid[:128, :256]
        shade = 1 + 0.11 * (boat.noise(y.shape, 12, rng) - 0.5) + rng.normal(0, 0.027, y.shape)
        if i in (0, 2):
            shade -= 0.4 * (y % 20 < 2)
            shade += 0.09 * (y % 20 == 3)
        if i == 3:
            shade -= 0.15 * (x % 32 < 2) + 0.075 * np.cos(x * np.pi / 16)
            shade -= 0.13 * ((y < 10) | (y > 118))
        a, b = i // 3 * 128, i % 3 * 256
        sheet[a : a + 128, b : b + 256] = shade[..., None] * tone
        if i in (5, 6):
            # Salt streaks below the rail, and a darker waterline.
            streak = boat.noise(y.shape, 4, rng).mean(axis=0)
            sheet[a : a + 128, b : b + 256] *= (1 - 0.24 * (y / 128) ** 3 + 0.8 * (streak - 0.5))[..., None]
    sheet[256:, 512:] = np.asarray(Image.open(CUTTER / "paint.webp").convert("RGB"))[256:, 512:]
    if modern:
        # The landing craft uses the wood swatch for a steel cargo deck. Scuff
        # two track lanes along it and pick out the high edge of each rib.
        x, y, w, h = DECK
        v, u = np.mgrid[:h, :w]
        tracks = np.abs(np.abs(u / w - 0.5) - 0.30) < 0.105
        light = 0.92 + 0.16 * tracks + 0.15 * (boat.noise(v.shape, 7, rng) - 0.5)
        light += 0.12 * rng.normal(size=v.shape)
        rib = v % 12
        light += 0.28 * (rib == 2) - 0.43 * (rib < 2)
        sheet[y : y + h, x : x + w] = light[..., None] * [177, 182, 174]
        # Navy work shirt and sleeves. Keep the exposed forearms.
        for patch, length in [(boat.SHIRTS[2], 1), (boat.ARMS[2], 0.56)]:
            x, y, w, h = patch
            sheet[y : y + round(h * length), x : x + w] = [66, 94, 116]
    return Image.fromarray(sheet.clip(0, 255).astype("u1"))


def box(b, x, y, z, w, length, h, paint):
    b.bar([(x, y - length / 2, z), (x, y + length / 2, z)], w, h, paint)


def spar(b, a, end, size, paint=DARK):
    lift = (1, 0, 0) if abs(end[2] - a[2]) > 1 else (0, 0, 1)
    b.bar([a, end], size, size, paint, lift=lift)


def panel(b, p, paint, out):
    v, u = np.mgrid[0 : 1 : complex(len(p)), 0 : 1 : complex(len(p[0]))]
    b.grid(p, np.stack([u, v], -1), paint, ("way", out))


def sail(b, foot, head, peak, clew, belly):
    v, u = np.mgrid[0:1:7j, 0:1:9j][..., None]
    lower = (1 - u) * np.array(foot) + u * np.array(clew)
    upper = (1 - u) * np.array(head) + u * np.array(peak)
    cloth = lower * (1 - v) + upper * v + np.sin(np.pi * u) * np.sin(np.pi * v) * [belly, 0.8, 0]
    for side in (-1, 1):
        panel(b, cloth, CLOTH, [side, 0, 0])


def sailor(b, detail, seat, turn=0):
    """The cutter's seated helmsman. His limbs ride with the hull."""
    _, cox = boat.crew()
    start = len(b.p)
    boat.boat_crew.crew(
        b, detail, [], cox, boat.rolled, dict(head=boat.HEADS, shirt=boat.SHIRTS, arm=boat.ARMS, leg=boat.LEG, hat=boat.HAT)
    )
    rotation = boat.boat_crew.turn("z", turn)
    for k in range(start, len(b.p)):
        b.p[k] = (b.p[k] - cox.hips) @ rotation.T + seat
        b.bones[k][:] = 1


def hoy(b, detail):
    # Sections along the keel. The transom and the bow rise clear of the cargo hatch.
    y = np.array([-18, -15, -11, -5, 2, 8, 13, 17, 19.8])
    w = np.array([3.5, 4.9, 5.7, 6, 5.95, 5.5, 4.3, 2.5, 0.2])
    z = 8.6 + 0.005 * y * y
    for s in (-1, 1):
        rail = np.c_[s * w, y, z]
        skin = [
            np.c_[s * w * f, y * l, np.full_like(y, h) if h else z - 1]
            for f, l, h in [(0.32, 0.82, 2.8), (0.74, 0.91, 4.4), (1, 1, 6.7), (1, 1, 0)]
        ]
        panel(b, skin, WOOD, [s, 0, 0])
        b.bar(rail - [0, 0, 0.65], 0.42, 1.4, PAINT)
        b.bar(rail, 0.52, 0.31, DECK)
        b.bar(skin[2], 0.47, 0.48, DARK)
        panel(b, [rail - [0, 0, 0.96], np.c_[y * 0, y, z - 0.96]], DECK, [0, 0, 1])
        spar(b, (0, 4, 29), (s * 5.7, -3, 8.7), 0.18)
        spar(b, (0, 4, 28), (s * 5, 9, 9), 0.15)
    box(b, 0, -17.8, 7.3, 7, 0.65, 5.6, WOOD)
    box(b, 0, -6, 8.6, 7, 10, 1.6, DARK)
    for x in range(-3, 4):
        box(b, x, -6, 9.5, 0.6, 9.6, 0.3, DECK)
    box(b, 0, -14, 9.9, 6.7, 2, 0.5, WOOD)
    sailor(b, detail, (-0.7, -14, 10.6))
    spar(b, (1.6, -18, 11), (1.6, -13.2, 11.8), 0.38)
    for side in (-1, 1):
        box(b, side * 3, 1.5, 9, 2, 3, 2.8, WOOD)
        sailor(b, detail, (side * 3, 1.5, 10.9), side * 35)
    spar(b, (0, 4, 7), (0, 4, 32), 0.84, WOOD)
    spar(b, (0, 4, 11), (13, -10, 12), 0.56, WOOD)
    spar(b, (0, 4, 26), (9, -5, 28), 0.48, DARK)
    sail(b, (0, 4, 11), (0, 4, 26), (9, -5, 28), (13, -10, 12), 3)
    spar(b, (0, 4, 30), (0, 19, 10), 0.19)
    sail(b, (0, 19, 10), (0, 4, 30), (0.2, 4, 29.5), (3, 5, 12), 2)
    for side in (-1, 1):
        panel(b, [[(0, 4, 32), (1, -3, 32)], [(0, 4, 29), (1, -3, 30)]], PAINT, [side, 0, 0])

    # Shorten the rig. The badge can still cover the upper sail at close zoom.
    for points in b.p:
        points[:, 2] -= 0.34 * np.maximum(points[:, 2] - 13, 0)


class LandingCraft(boat.Shape):
    def grid(self, p, uv, box, out, **options):
        if box == boat.HAT:
            # Replace the helmsman's broad straw brim with the rolled edge
            # and domed crown of a steel helmet before computing normals.
            center = p[:, :-1, :2].mean(axis=1, keepdims=True)
            height = p[..., 2] - p[..., 2].min()
            radius = np.interp(height, [0, 0.06, 0.48, 0.65, 0.69], [0.84, 0.77, 0.70, 0.44, 0.005])
            p[..., :2] = center + boat.unit(p[..., :2] - center) * radius[..., None]
            p[..., 2] += height * 0.25
            box = STEEL
        super().grid(p, uv, box, out, **options)


def canvas(b, x, y, detail):
    # A roll lashed along the inside of the gunwale, clear of the tracks.
    line = np.array([[x, y + d, 8.5] for d in (-4, -3.8, 3.8, 4)])
    sides = [10, 7, 5][detail]
    q = boat.rolled(line, [0.02, 0.94, 0.94, 0.02], sides)
    uv = np.stack(np.broadcast_arrays(np.linspace(0, 1, sides + 1), np.linspace(0, 1, 4)[:, None]), -1)
    b.grid(q, uv, boat.CANVAS, ("from", line.mean(0)), wrap=True)
    for d in (-2.4, 2.4):
        band = boat.rolled(line[1:3] * [1, 0, 1] + [[0, y + d - 0.23, 0], [0, y + d + 0.23, 0]], 1, sides)
        b.grid(band, uv[:2], DARK, ("from", band.mean((0, 1))), wrap=True)


def landing(b, detail):
    box(b, 0, -0.5, 4.1, 19, 37, 2.5, STEEL)
    panel(b, [[(x, y, 5.55) for x in (-8.2, 8.2)] for y in (-18, 18.3)], DECK, [0, 0, 1])
    canvas(b, -7.2, -3, detail)
    canvas(b, 7.2, 3, detail)
    for s in (-1, 1):
        x = s * 9
        box(b, x, -0.5, 6.8, 1.7, 37, 5.2, STEEL)
        box(b, x, -0.5, 9.4, 1.9, 37, 0.45, EDGE)
        box(b, x, 7, 9.65, 1.95, 15, 0.16, PAINT)
        for y in range(-16, 18, 4):
            box(b, s * 9.85, y, 6.65, 0.42, 0.55, 4.85, EDGE)
        for y in (-16, 16):
            box(b, x, y, 9.93, 0.8, 1.6, 0.88, GLASS)
        # The lifting arms rise from both side rails to the top of the ramp.
        spar(b, (x, 11, 9.7), (x, 19.5, 13.1), 0.65, GLASS)
        box(b, x, 18.9, 12.8, 1.35, 1.4, 1.4, STEEL)
    # Ramp, hinge and raised traction bars.
    b.bar([(0, 17.65, 4), (0, 19.65, 13.1)], 19.6, 0.92, STEEL, lift=(0, -1, 0))
    for k in range(8):
        box(b, 0, 18.3 + k * 0.22, 4.45 + k, 19.4, 0.42, 0.38, EDGE)
    box(b, 0, 19.6, 13.15, 19.8, 1.05, 0.72, EDGE)
    # Open tank well, outboard helm and engine vents. Nothing high across the stern.
    box(b, 0, -18, 6.4, 17, 1, 2.4, STEEL)
    box(b, -8, -14, 8.2, 3.8, 8, 3.4, STEEL)
    sailor(b, detail, (-8, -15, 10.3))
    box(b, -8, -11, 10.7, 3.9, 1, 2.6, STEEL)
    box(b, -8, -11, 12, 4, 1.2, 0.5, PAINT)
    box(b, 8, -14, 7.8, 3, 8, 3, GLASS)
    for y in range(-17, -10):
        box(b, 8, y, 9.35, 3, 0.46, 0.28, EDGE)
    if detail == 0:
        for y in np.linspace(-17.4, 15.8, 10):
            box(b, 0, y, 5.62, 16, 0.21, 0.16, EDGE)


def stone(original):
    """Reuse the invisible base that keeps the ring at the same radius."""
    level = original["models"]["ship"]["levels"][-1]
    (c, n), (i, count) = level["corners"], level["indices"]
    v = np.fromfile(CUTTER / "mesh.v", CORNER)[c : c + n]
    t = np.fromfile(CUTTER / "mesh.i", "<u2")[i : i + count].reshape(-1, 3)
    own = np.fromfile(CUTTER / "skin.v", SKIN)["bones"][c : c + n, 0] == 0
    vertices = v[own].view([("p", "<f4", 3), ("n", "i1", 4), ("uv", "<u2", 2), ("x", "u1", 4)])
    return vertices, (np.cumsum(own) - 1)[t[own[t].all(1)]]


def build(name, draw, folder):
    original = json.loads((CUTTER / "manifest.json").read_text())
    levels = []
    for detail in range(3):
        b = LandingCraft() if draw is landing else boat.Shape()
        draw(b, detail)
        level = b.level(stone(original))
        uv = level["uv"] * boat.SIZE
        level["extra"][(uv[:, 0] // 256 == 1) & (uv[:, 1] // 128 == 1), 0] = 250
        levels.append(level)
    poses = np.fromfile(CUTTER / "poses.f32", "<f4").reshape(-1, original["bones"], 3, 4)
    pack(folder, {name: levels}, palette(draw is landing), 87, poses[:, :2], base=original["base"], clips=original["clips"])


if __name__ == "__main__":
    for name, draw in [("hoy", hoy), ("landing-craft", landing)]:
        path = ROOT / ("unit-" + name)
        if sys.argv[1:] == ["--check"]:
            with tempfile.TemporaryDirectory() as tmp:
                build(name, draw, tmp)
                for f in path.iterdir():
                    assert f.read_bytes() == (Path(tmp) / f.name).read_bytes(), f
        else:
            build(name, draw, path)
