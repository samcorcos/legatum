"""Close Spearman for #4543. Run after spears.py and steps.py. No animation data is duplicated."""
import json
from pathlib import Path
import sys

import numpy as np
from PIL import Image

sys.path.append(str(Path(__file__).resolve().parents[1]))
from pack import pack
import close_clothes
import close_figure
import footman as F
import spears as S
from footman import bump, grid, mix, noise, smooth, tone, tube

HOLD = {F.SHIELD: 1.}
R = 8.4
JOINTS = np.linspace(-1., 1., 7)  # Match planks(71) on the play copy.


def timber(u, v):
    x, y = u * 2 - 1, v * 2 - 1
    k = np.clip(np.searchsorted(JOINTS, x) - 1, 0, 5)
    seam = np.min([abs(x - a) for a in JOINTS], 0)
    wash = noise(10, u.shape, (11, 16)) - .5
    grain = x * (1 + .26*np.cos(3.77*k)) + .015*np.sin(y*(4+k) + k*3.1) + .037*wash
    for a, b in ((-.48, -.37), (.59, .25), (-.18, .58)):
        d = np.hypot(x - a, .51 * (y - b))
        grain += .047 * bump(d, .042, .049)
        wash -= .62 * bump(d, 0, .038)
    cut = .115 * np.sin(grain * 113) + .065 * np.sin(grain * 231)
    light = 1.02 + .1 * np.sin(2.7 * k) + .26 * wash + cut
    light += .26 * bump(seam, .027, .011) - .59 * bump(seam, 0, .015)
    r = np.hypot(x, y)
    light -= .35 * bump(r, .88, .055) + .44 * bump(r, .23, .052)
    out = tone(S.WOOD, light)
    for a, b, slope, length in ((-.49, -.21, .7, .062), (.43, -.4, -.62, .048), (.55, .38, .82, .063), (-.54, .12, -.41, .071)):
        delta = y - b - slope * (x - a) + .035 * wash
        span = bump(x, a, length)
        out = mix(out, (65, 36, 21), span * bump(delta, 0, .017))
        out = mix(out, (199, 144, 95), span * bump(delta, -.022, .012))
    return out


def boards(sheet, fine):
    box = sheet.patch('boards', 416, 416, timber)
    # Individual staves bevel towards the join. The last few millimetres tuck inside the binding.
    for left, right in zip(JOINTS, JOINTS[1:]):
        x = np.linspace(max(-.94, left), min(.94, right), 10 if fine else 6)
        x[1], x[-2] = x[0] + .013, x[-1] - .013
        v = np.linspace(-1, 1, 10 if fine else 6)
        z = v[:, None] * np.sqrt(.944 ** 2 - x ** 2)
        r = np.hypot(x, z)
        y = 1.62 - .44 * r ** 2
        y[:, [0, -1]] -= .105
        p = np.stack([-R * np.broadcast_to(x, z.shape), y, -R * z], 2)
        yield grid(p, box, HOLD, us=.5 + .5 * x[None, :], vs=.5 + .5 * z, inside=[0, -60, 0], gloss=12)


def hide(u, v):
    flecks = noise(41, u.shape, (12, 144)) - .5
    wear = noise(42, u.shape, (4, 38))
    light = .95 + .44 * flecks + .71 * wear * bump(v, .48, .09)
    light += .39 * bump(v, .2, .049) - .48 * bump(v, .32, .048)
    return tone((108, 61, 34), light)


def bronze(u, v):
    hammered = noise(48, u.shape, (19, 52)) - .5
    dark = .48 * bump(v, .7, .05) + .25 * bump(v, 1, .045)
    return tone((182, 135, 71), 1.03 + .49 * hammered - dark + .38 * bump(v, .85, .035))


def shield_rings(rows, n, box, gloss):
    a = np.linspace(0, 2 * np.pi, n + 1)
    p = [np.stack([r * np.sin(a), np.full_like(a, y), r * np.cos(a)], 1) for r, y in rows]
    return grid(p, box, HOLD, inside=[0, 1, 0], gloss=gloss)


class Detail:
    def __init__(self, fine):
        self.fine = fine
        self.sleeve = (32 if fine else 17, 9, 6)

    def head(self, sheet):
        return close_figure.head(sheet, self.fine)

    def drape(self, rows, box, skirt):
        return close_clothes.drape(rows, box, self.fine, skirt)

    def collar(self, sheet):
        return close_clothes.collar(sheet, self.fine)

    def knot(self, belt):
        # The return of the tie wraps diagonally around the two loose ends.
        for sign in (-1, 1):
            a = np.linspace(-1.65, 1.65, 9 if self.fine else 5)
            path = F.HIPS + np.stack([.62 + sign*.18 + .16*np.sin(a),
                                      3.64 + .52*np.cos(a), 2.76 + .48*np.sin(a)], 1)
            yield tube(path, [(.17,.088)]*len(a), 6, belt, {'pelvis': 1.},
                       look=[0,1,0], power=3, gloss=46)

    def sandals(self, sheet):
        return close_clothes.sandals(sheet, self.fine)

    def spear(self, sheet):
        return close_clothes.spear(sheet, self.fine)

    def arm(self, man, sheet, side):
        return [close_figure.arm(man, sheet, self.fine, side), *close_figure.fist(man, sheet, self.fine, side)]

    def shield(self, sheet):
        fine = self.fine
        n = 80 if fine else 44
        out = list(boards(sheet, fine))
        behind = sheet.patch('behind', 192, 192, S.planks(75, (128, 82, 46)))
        out.append(S.flat_dish(R, [(0, 1.25), (.9, .92), (.96, .97)], n, behind, HOLD, back=True))
        binding = sheet.patch('binding', 556, 42, hide)
        rim = [(.878, 1.15), (.89, 1.36), (.907, 1.45), (.929, 1.41), (.969, 1.4),
               (.994, 1.32), (1.005, 1.18), (1.005, 1.01), (.994, .89), (.949, .84), (.91, .94)]
        out.append(shield_rings([(r * R, y) for r, y in rim], n, binding, 42))
        metal = sheet.patch('boss', 188, 92, bronze)
        dome = [(0., 3.04), (.28, 3.02), (.56, 2.95), (.84, 2.8), (1.12, 2.54), (1.26, 2.24),
                (1.33, 1.88), (1.43, 1.81), (1.89, 1.77), (2., 1.72), (2.05, 1.48)]
        out.append(shield_rings(dome, 36 if fine else 20, metal, 181))
        # Domed fasteners through the flange and the folded rawhide.
        for count, radius, depth, width in [(4, 1.67, 1.77, .156), (26, 7.92, 1.38, .124)]:
            for a in np.arange(count) * (2 * np.pi / count):
                x, z = radius * np.sin(a), radius * np.cos(a)
                out.append(tube([[x, depth + t * width, z] for t in (1, .74, .28, -.42)],
                                [width * s for s in (.27, .79, 1, .84)], 6 if fine else 4,
                                metal, HOLD, gloss=143, ends=(True, False)))
        bar = sheet.patch('bar', 24, 60, S.leather(29, (120, 78, 44)))
        out.append(tube([[-3.4, .95, 0], [-2., .25, 0], [0, 0, 0], [2., .25, 0], [3.4, .95, 0]],
                        [.4, .42, .45, .42, .4], 10, bar, HOLD))
        return out


def build(folder):
    # The patch sizes here are already in texels. The source builder uses a smaller sheet.
    size, density = F.SHEET, F.FINE
    try:
        F.SHEET, F.FINE = np.array([2048, 1024]), 1.
        write(folder)
    finally:
        F.SHEET, F.FINE = size, density


def write(folder):
    sheet, man = F.Sheet(), F.Man(S.LEVY, holds='boss')
    stones, _ = F.stone(sheet)
    sheet.patch('boards', 416, 416, timber)
    sheet.patch('portrait', 366, 320, close_figure.face)
    sheet.patch('working-arm', 232, 320, close_figure.skin)
    sheet.patch('ash', 90, 400, close_clothes.ash)
    sheet.patch('binding', 556, 42, hide)
    for name, w, h in [('tunic', 544, 248), ('skirt', 544, 192), ('sleeve', 240, 118)]:
        sheet.patch(name, w, h, close_clothes.weave(name))
    levels = [S.levy(man, 0, sheet, Detail(fine)) for fine in (True, False)]
    for level in levels:
        print(sum(len(m.f) for m in level) + len(stones[0].f), 'triangles', flush=True)
    blocks = [stones[0]] + [m for m in levels[0] if not m.w[:, [F.WEAPON, F.SHIELD]].any()]
    F.sky(levels[0] + levels[1], blocks)
    # The shield moves independently. Its rim, board seams and boss shade one another.
    shields = [[m for m in level if m.w[:, F.SHIELD].any()] for level in levels]
    F.sky(shields[0] + shields[1], shields[0])
    copies = []
    for meshes in levels:
        meshes = [stones[0], *meshes]
        offsets = np.cumsum([0] + [len(m.v) for m in meshes])
        indices = np.concatenate([m.f + i for i, m in zip(offsets, meshes)])
        v = np.concatenate([m.v for m in meshes])
        skin = F.quantised(np.concatenate([m.w for m in meshes]))
        copies.append(dict(pos=v['p'], normal=F.unit(v['n'][:, :3]), open=v['n'][:, 3] / 127.,
                           extra=v['extra'], uv=v['uv'] / 65535, tris=indices,
                           bones=skin[:, :4], weights=skin[:, 4:] / 255.))
    original = F.ROOT / 'assets/tabletop/unit-foot'
    bones = json.loads((original / 'manifest.json').read_text())['bones']
    poses = np.fromfile(original / 'poses.f32', '<f4').reshape(-1, bones, 3, 4)
    paint = Image.fromarray(np.rint(sheet.rgb).astype('u1'))
    pack(folder, {'foot': copies}, paint, lossy=90, poses=poses, poses_of='unit-foot', light=original)


if __name__ == '__main__':
    build(F.ROOT / 'assets/tabletop/unit-foot-close')
