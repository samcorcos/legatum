"""Ha Long Bay's water on the tabletop. The board opens the bay into the shores itself (`bay` in crates/render/src/board/wonders.rs)
and paints it as the sea it joins. This gives it only what the sea does not have: a jade tint, a pale line where the rocks
stand in the water, and the ground of the low isle a piece stands on. The rocks were made by a Blender script that is not in this
repository: `halong.npz` holds them and their ground as it left them, so that every build starts from the same corners."""
from pathlib import Path
import numpy as np
from PIL import Image
from wonder_kit import HIGH, PAINT, edge, field, mixed, noise, rgb, smooth, texture

# The lowest corner of the rocks, under the water.
DEEP = -.92
ISLE = 1.8, -15.1


def waterline(tri):
    """Where these triangles cut the water's surface: a thin line of foam, and the darker water round it."""
    line, luck = np.zeros((PAINT, PAINT)), np.random.default_rng(101)
    for _ in range(60):
        a = luck.random((2, len(tri), 1))
        a = np.where(a.sum(0) > 1, 1 - a, a)
        p = tri[:, 0] + (tri[:, 1] - tri[:, 0]) * a[0] + (tri[:, 2] - tri[:, 0]) * a[1]
        p = p[abs(p[:, 2]) < .8]
        at = ((p[:, :2] + 36) / 72 * PAINT).astype(int).clip(0, PAINT - 1)
        line[at[:, 1], at[:, 0]] = 1
    soft = lambda r: np.asarray(Image.fromarray((line * 255).astype(np.uint8)).resize((PAINT // r,) * 2, Image.BOX).resize((PAINT,) * 2, Image.BICUBIC)) / 255.
    return smooth(.10, .5, soft(4)), smooth(.02, .4, soft(16))


def ragged(a):
    """How far out the low isle's side lies this way, against a round one."""
    return 1 + .10 * np.sin(2 * a + .6) + .08 * np.sin(3 * a + 2) + .05 * np.sin(5 * a)


def whole(v, tris, at):
    """The corners of the one solid thing nearest a place."""
    _, same = np.unique(v['pos'].round(3), axis=0, return_inverse=True)
    part, tris = np.arange(same.max() + 1), same.ravel()[tris]
    while True:
        least = part[tris].min(1)
        new = part.copy()
        for k in range(3):
            np.minimum.at(new, tris[:, k], least)
        if (new == part).all():
            return new[same.ravel()] == new[same.ravel()[np.hypot(*(v['pos'][:, :2] - at).T).argmin()]]
        part = new


def halong(pack):
    x, y = field()
    small, mid, big = (noise(x.shape, s, 100 + k) for k, s in enumerate((3.5, 12, 40)))
    made = np.load(Path(__file__).with_name('halong.npz'))
    levels = [(made[f'v{k}'], made[f'i{k}'].reshape(-1, 3)) for k in range(2)]
    shift = DEEP - levels[0][0]['pos'][:, 2].min()
    for v, tris in levels:
        v['pos'][:, 2] += shift
        # The isle was a six-sided slab.
        own = whole(v, tris, ISLE)
        at = v['pos'][own, :2] - ISLE
        v['pos'][own, :2] = ISLE + at * ragged(np.arctan2(at[:, 1], at[:, 0]))[:, None]
    # The rocks stand clear of every road, so one model does for all.
    pack.mesh.pop('HaLongBay-road', None)
    pack.mesh['HaLongBay'] = [(v, tris.tobytes()) for v, tris in levels]
    foam, shade = waterline(levels[0][0]['pos'][levels[0][1]].astype(float))
    isle = np.hypot(x - ISLE[0], y - ISLE[1]) / ragged(np.arctan2(y - ISLE[1], x - ISLE[0])) + .3 * mid
    c = mixed(np.broadcast_to(rgb(64, 124, 112), (*x.shape, 3)), rgb(38, 86, 84), shade)
    c = mixed(c, rgb(206, 222, 208), foam * smooth(-1.2, .4, small))
    tint = .42 * smooth(1., .55, edge(x, y) + .08 * mid) + .3 * shade + .35 * foam
    grass = mixed(rgb(96, 114, 62), rgb(126, 130, 80), smooth(-.6, 1.2, mid)) * texture('grassland/texture-1024')
    c = mixed(c, grass, smooth(9.6, 8.6, isle))
    alpha = np.maximum(tint.clip(0, 1), smooth(9.8, 9., isle))
    pack.ground('HaLongBay', np.dstack([c, alpha]), None)
    old = (2 * (made['high'] / 65535.) - .5) * 36
    low = isle.reshape(HIGH, 2, HIGH, 2).mean((1, 3))
    pack.heights('HaLongBay', np.where(old > 3.5, old + shift, 2.5 * smooth(9.4, 8, low)))
