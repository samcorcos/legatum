#!/usr/bin/env python3
"""The 3D map's Settler, Scout, Trench Infantry and Infantry, reworked from the packs as first shipped.

    python3 tools/art/tabletop/units/civil_modern.py [UNIT ...]            write assets/tabletop/unit-<unit>/
    python3 tools/art/tabletop/units/civil_modern.py --check [UNIT ...]    make them again elsewhere and compare every byte

It reads its input from Git at SOURCE, needs NumPy and Pillow (made with 1.26.4 and 10.2.0), and ends with roll.py and idle.py.
Axes: x east, y south, z up. A figure faces +y, so his left is +x."""
import sys, tempfile
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import B, Pack, idle, mix, noise, rgb, step  # noqa: E402
from figure import X, Y, Z, Figure, Hand, Poser, about, at, basis, between, curve, fall, foot, hand_paint, keys, limb, march, turned, turns, unit  # noqa: E402
import roll  # noqa: E402

ROOT = Path(__file__).resolve().parents[4]
SOURCE = '7450f6e19f3f2c27316f774be2e4493509fe028f'
HEAD = [B['neck_01'], B['Head']]
HAND = {'l': B['hand_l'], 'r': B['hand_r']}


def look(pack, row, up, aside=0, lean=0):
    """Lift the chin by `up` degrees, turn it to his left by `aside`, two fifths in the neck."""
    v = np.array([up, lean, -aside], float)
    pack.turn(row, HEAD, pack.J['neck_01'], v * .4)
    pack.turn(row, HEAD[1:], pack.J['Head'], v * .6)


def dark(p, spots, wide):
    """How near places are to the nearest of some spots: 1 on one, 0 from `wide` away. For the shadow beside a strap."""
    cell = wide / 3
    if not len(spots):
        return np.zeros(len(p))
    lo = np.minimum(p.min(0), spots.min(0)) - 4 * cell
    size = np.ceil((np.maximum(p.max(0), spots.max(0)) - lo) / cell).astype(int) + 5
    grid = np.zeros(size, 'f4')
    grid[tuple(((spots - lo) / cell).round().astype(int).T)] = 1
    for axis in range(3):
        for _ in range(2):
            grid = np.maximum(grid, (np.roll(grid, 1, axis) + grid + np.roll(grid, -1, axis)) / 3)
    return np.clip(grid[tuple(((p - lo) / cell).round().astype(int).T)] * 1.6, 0, 1)


def crease(s, narrow=.35):
    """The light on folds: `s` is a wave from -1 to 1. A thin dark valley, and a broad pale ridge."""
    return .42 * step(s, -.2, .9) - 1. * (1 - step(np.abs(s + 1), 0, narrow * 2))


def bends(t, J, a, joint, c, size, seed):
    """Folds that fan out from the inside of a bent elbow or knee."""
    p, o = t['p'], J[joint]
    one, two = J[a] - o, J[c] - o
    inside = one / np.linalg.norm(one) + two / np.linalg.norm(two)
    inside = inside / max(np.linalg.norm(inside), 1e-3)
    along = one / np.linalg.norm(one) - two / np.linalg.norm(two)
    along /= np.linalg.norm(along)
    d = p - o - inside * 1.2 * size
    wave = np.sin(np.arctan2(d @ along, np.abs(d @ -inside) + .35) * 7 + 1.3 * noise(p, 1.6, seed))
    near = np.exp(-((p - o) @ along / (1.7 * size)) ** 2)
    return crease(wave) * near


def cloth(t, tone, folds, weave=.05, seed=5):
    """Wool or linen: a ramp from shade to light along `folds`, a little mottle, lighter where it faces up."""
    p, n = t['p'], t['n']
    v = folds + weave * noise(p, .28, seed) + .10 * noise(p, 2.2, seed + 1) + .16 * n[:, 2]
    deep, base, light = tone
    return np.where((v < 0)[:, None], mix(base, deep, np.clip(-v, 0, 1)), mix(base, light, np.clip(v * 1.6, 0, 1)))


def grey(c):
    return c @ [.3, .59, .11]


def skin(c, tone, much=.55):
    """The old skin, with its shades kept, towards a less orange tone."""
    g = grey(c)
    return mix(c, np.asarray(tone) * (g / .66)[:, None], np.full(len(c), much))


def ramp(v, tone):
    """Shade, base and light at -1, 0 and 1."""
    deep, base, light = tone
    return np.where((v < 0)[:, None], mix(base, deep, np.clip(-v, 0, 1)), mix(base, light, np.clip(v, 0, 1)))


def ahead(p):
    """Places as seen from straight in front of him: to the viewer's right, towards the viewer, up."""
    c, s = np.cos(np.radians(17)), np.sin(np.radians(17))
    return c * p[:, 0] - s * p[:, 1], s * p[:, 0] + c * p[:, 1], p[:, 2]


LEATHER = [rgb(42, 26, 19), rgb(118, 78, 52), rgb(184, 134, 94)]
WOOD = [rgb(46, 28, 18), rgb(114, 76, 48), rgb(170, 122, 82)]
STEEL = [rgb(44, 48, 56), rgb(128, 133, 140), rgb(206, 210, 214)]
FACE = rgb(226, 172, 134)


def boots(t, new, on):
    """Brown leather with a dark sole, a worn toe and laces."""
    p, n = t['p'], t['n']
    v = .12 * noise(p, .8, 3) + .45 * n[:, 2] - .15
    laces = (np.sin(p[:, 2] * 9) > .2) & (n[:, 1] > .35) & (p[:, 2] > 4.2)
    v = np.where(laces, v + .5, v)
    new[on] = ramp(np.where(p[:, 2] < 3.35, -1, v), [rgb(38, 24, 17), rgb(98, 64, 42), rgb(164, 116, 80)])[on]


def rifle(t, new, on):
    """Walnut and dull steel, with their old shades."""
    old = t['old']
    g, wood = grey(old), step(old[:, 0] - old[:, 2], .08, .2)
    blade = t['p'][:, 2] > (28 if t['p'][:, 0].mean() > 0 else 32.2)
    new[on] = mix(ramp((g - .55) / .3 + .25 * blade, STEEL), ramp((g - .42) / .2, WOOD), wood)[on]


def thin(pack, share):
    """The bayonet, much too wide for its length, drawn in to its own middle line."""
    for level, (first, count) in enumerate(k['indices'] for k in pack.levels):
        c = pack.corners(level)
        p = pack.v['p'][c].astype(float)
        part = pack.parts(p, pack.i[first:first + count].reshape(-1, 3).astype(int))
        for k in np.unique(part[pack.bone[c] == 19]):
            mine = np.flatnonzero(part == k)
            if p[mine, 2].min() > 27:
                low, tip = (p[mine][on].mean(0) for on in (p[mine, 2] < p[mine, 2].min() + .8, p[mine, 2] > p[mine, 2].max() - .1))
                line = low + (tip - low) * ((p[mine, 2] - low[2]) / (tip[2] - low[2]))[:, None]
                pack.v['p'][c.start + mine] = line + (p[mine] - line) * [share, share, 1]


def infantry(pack):
    """The Infantry looks up, holds his grenade high and clear of his head, and wears olive drab with pale webbing."""
    J = pack.J
    ARM = [B['upperarm_r'], B['lowerarm_r'], HAND['r'], 20]

    def edit(row, clip, x):
        # He throws as he did. Only what comes before and after is new.
        keep = 1 if clip != 'strike' else 1 - step(x, 0, .22) + step(x, .74, 1)
        look(pack, row, 12 + 12 * keep, 0)
        pack.turn(row, ARM, J['upperarm_r'], np.array([13., -15, 0]) * keep)

    def rule(t):
        p, n, old, bone, lo, hi = (t[k] for k in ('p', 'n', 'old', 'bone', 'lo', 'hi'))
        g, new, (x, y, z) = grey(old), old.copy(), ahead(p)
        olive = [rgb(40, 43, 28), rgb(110, 114, 78), rgb(176, 176, 132)]
        drab = [rgb(38, 39, 27), rgb(98, 98, 68), rgb(158, 154, 114)]
        web = [rgb(84, 68, 40), rgb(186, 164, 114), rgb(236, 218, 170)]
        body = bone < 19
        arm = np.isin(bone, [4, 7, 8, 13, 14]) & (hi[:, 0] - lo[:, 0] < 8) & (lo[:, 1] > -7)
        leg = (lo[:, 2] < 6) & (hi[:, 2] > 15) & (hi[:, 2] < 23)
        head, foot = np.isin(bone, [5, 6]) & (lo[:, 2] > 33), (hi[:, 2] < 7) & (lo[:, 2] > 2.8) & body & (bone > 0)
        jacket = (lo[:, 2] > 23) & (hi[:, 2] > 34.2) & (lo[:, 1] > -7) & (hi[:, 0] - lo[:, 0] > 10)
        skirt = (hi[:, 2] < 25.2) & (lo[:, 2] > 18) & (hi[:, 0] - lo[:, 0] > 9) & (bone > 0)
        flap = (hi[:, 2] < 22.8) & (lo[:, 2] > 19) & (hi[:, 2] - lo[:, 2] < 3)
        pouch = (lo[:, 2] > 23) & (hi[:, 2] < 25.9) & (bone > 0) & ~np.isin(bone, [9, 15, 19])
        can = (hi[:, 0] < -4.5) & (hi[:, 2] < 25.5) & (lo[:, 2] > 19.5) & ~flap
        bag = lo[:, 1] < -7

        old_folds = np.clip((g - .42) / .2, -1, 1)
        round_ = np.arctan2(p[:, 0], p[:, 1])
        folds = np.zeros(len(p))
        for side, hand in (('l', 1), ('r', -1)):
            mine = np.sign(p[:, 0]) == hand
            folds = np.where(arm & mine, .9 * bends(t, J, f'upperarm_{side}', f'lowerarm_{side}', f'hand_{side}', 1.3, 2)
                             + .5 * bends(t, J, f'spine_03', f'upperarm_{side}', f'lowerarm_{side}', 1.3, 4), folds)
            folds = np.where(leg & mine, .6 * bends(t, J, f'thigh_{side}', f'calf_{side}', f'foot_{side}', 1.7, 6)
                             + .16 * crease(np.sin(p[:, 2] * 1.3 + 2.2 * noise(p, 2.4, 9)), .25) * step(p[:, 2], 8, 10), folds)
        hang = crease(np.sin(round_ * 9 + 1.6 * noise(p, [2, 2, 5], 11)), .3) * (.25 + .5 * step(z, 21, 24))
        folds = np.where(skirt | flap, .55 * hang + .5 * old_folds, folds)
        folds = np.where(jacket, .95 * old_folds, folds)
        wool = arm | leg | skirt | flap | jacket
        new[wool] = cloth(t, olive, folds)[wool]
        new[leg] = cloth(t, drab, folds)[leg]

        # Webbing: two braces, a belt, pouches and gaiters.
        brace = np.minimum(np.abs(x - np.interp(z, [25, 33.8], [-2.17, -2.66])), np.abs(x - np.interp(z, [25, 33.6], [1.44, 2.77])))
        strap = jacket & (n[:, 1] > -.2) & (y > 0) & (brace < .3) & (z > 25)
        belt = jacket & (z < 25.3) & (z > 23.7)
        gaiter = leg & (z < 7.9)
        lit = np.clip((g - .6) / .22, -1, 1) + .2 * n[:, 2]
        canvas = strap | belt | pouch | can
        new[canvas] = ramp(np.where(strap, .35 + .15 * noise(p, .3, 8), lit), web)[canvas]
        new[pouch & (np.abs(p[:, 2] - 24.85) < .07)] = web[0]
        new[belt & (np.abs(x + .35) < .55) & (n[:, 1] > 0)] = rgb(150, 132, 92)
        lace = np.abs(np.abs(np.arctan2(p[:, 0] - np.sign(p[:, 0]) * 3.4, p[:, 1]) * np.sign(p[:, 0])) - 1.4) < .12
        new[gaiter] = ramp(.22 * np.sin(z * 6) - .1 + .25 * noise(p, .9, 7) - 1. * lace, web)[gaiter] * .94
        near = dark(p, p[strap | belt | pouch], .55) * (wool & ~strap & ~belt & ~gaiter)
        new = mix(new, olive[0], .62 * near)

        # The pack, darker than the braces so that it stands off them.
        kit = [rgb(66, 56, 36), rgb(154, 138, 96), rgb(210, 194, 146)]
        plain = bag & (old[:, 0] - old[:, 2] > .2) & (g > .4)
        new[bag] = ramp((g - .52) / .22 + .15 * n[:, 2], kit)[bag]
        new[bag & ~plain & (z > 32)] = ramp((g - .36) / .2 + .3 * n[:, 2], drab)[bag & ~plain & (z > 32)]

        shell = head & (hi[:, 2] > 41.2)
        new[shell] = ramp((g - .3) / .2 + .25 * n[:, 2] - .05, [rgb(40, 40, 27), rgb(104, 100, 68), rgb(196, 184, 138)])[shell]
        face = head & ~shell & (hi[:, 2] > 39) & (old[:, 0] > .45)
        new[face] = skin(old, FACE)[face] * 1.06
        fist = np.isin(bone, [9, 15]) & (hi[:, 2] - lo[:, 2] < 5)
        new[fist] = skin(old, FACE)[fist] * 1.04
        boots(t, new, foot)
        rifle(t, new, bone == 19)
        shot = (bone == 20) & (hi[:, 2] - lo[:, 2] > 1.5)
        middle = np.array([-6.45, 1.85, 43.9])
        cut = np.minimum(np.abs(np.sin((p[:, 2] - middle[2]) * 5)), np.abs(np.sin(np.arctan2(*(p - middle)[:, :2].T) * 4)))
        new[shot] = ramp(np.where(cut < .2, -.7, .1 + .5 * n[:, 2]), [rgb(26, 29, 22), rgb(66, 72, 54), rgb(124, 130, 102)])[shot]
        return new

    pack.paint(rule)
    thin(pack, .55)
    pack.stand(edit)


def trench(pack):
    """The Trench Infantry lifts his head and holds his pack's strap. His coat gets buttons, a front edge and hanging folds."""
    J, near = pack.J, pack.corners(0)
    spots, bone = pack.v['p'][near].astype(float), pack.bone[near]
    wood = spots[bone == 19]
    stock = [wood[np.abs(wood[:, 2] - z) < 1.2].mean(0) for z in (13, 32)]
    palm = spots[bone == HAND['l']].mean(0)

    def edit(row, clip, x):
        was, chest = row.copy(), B['spine_03']
        look(pack, row, 27, 4)
        keep = 1 if clip != 'strike' else 1 - step(x, 0, .15) + step(x, .85, 1)
        pack.turn(row, [HAND['l']], J['hand_l'], np.array([0, 30., 0]) * keep)
        row[HAND['l'], :, 3] += row[chest, :, :3] @ np.array([-.7, -.55, .7]) * keep
        if clip == 'strike':
            # The bayonet's tip dipped as he thrust. It keeps a little above the level now, and both hands go with the rifle.
            aim = row[19, :, :3] @ np.array([.02, -.04, 1.])
            lift = max(0, 6 - np.degrees(np.arcsin(aim[2] / np.linalg.norm(aim)))) * step(x, .06, .16) * (1 - step(x, .6, .72))
            grip, side = row[HAND['r'], :, :3] @ J['hand_r'] + row[HAND['r'], :, 3], np.cross(aim, [0, 0, 1.])
            up = idle.turned(np.radians(lift) * side / np.linalg.norm(side))
            for b in (HAND['l'], HAND['r'], 19, 20):
                row[b] = np.c_[up @ row[b, :, :3], up @ (row[b, :, 3] - grip) + grip]
            pack.arm(row, was, 'r')
            # His left hand closes on the stock. It hung up to 1.7 beside it.
            low, high, at = (row[b, :, :3] @ q + row[b, :, 3] for b, q in ((19, stock[0]), (19, stock[1]), (HAND['l'], palm)))
            along = (high - low) / np.linalg.norm(high - low)
            off = low + along * (along @ (at - low)) - at
            gap = np.linalg.norm(off)
            row[HAND['l'], :, 3] += off / gap * max(gap - .5, 0) * step(x, .08, .18) * (1 - step(x, .56, .66))
        pack.arm(row, was, 'l')

    def rule(t):
        p, n, old, bone, lo, hi = (t[k] for k in ('p', 'n', 'old', 'bone', 'lo', 'hi'))
        g, new, (x, y, z) = grey(old), old.copy(), ahead(p)
        blue = [rgb(50, 56, 70), rgb(126, 136, 152), rgb(192, 201, 212)]
        body = (bone > 0) & (bone < 19)
        arm = np.isin(bone, [4, 7, 8, 13, 14]) & (hi[:, 0] - lo[:, 0] < 9.5) & (hi[:, 2] - lo[:, 2] > 2) & (lo[:, 1] > -7)
        leg = (lo[:, 2] < 6) & (hi[:, 2] > 15) & (hi[:, 2] < 23)
        head = np.isin(bone, [5, 6]) & (lo[:, 2] > 33)
        jacket = (lo[:, 2] > 23) & (hi[:, 2] > 34.5) & (lo[:, 1] > -7) & (hi[:, 0] - lo[:, 0] > 10)
        skirt = (lo[:, 2] < 21) & (hi[:, 2] > 20) & (lo[:, 2] > 11) & body & ((hi[:, 0] - lo[:, 0] > 9) | (bone == 16))
        bag = lo[:, 1] < -7
        hide = step(old[:, 0] - old[:, 2], .1, .22) * (jacket & (z < 33.6))

        folds = np.zeros(len(p))
        for side, hand in (('l', 1), ('r', -1)):
            mine = np.sign(p[:, 0] - .7) == hand
            folds = np.where(arm & mine, .6 * bends(t, J, f'upperarm_{side}', f'lowerarm_{side}', f'hand_{side}', 1.4, 2)
                             + .5 * bends(t, J, 'spine_03', f'upperarm_{side}', f'lowerarm_{side}', 1.4, 4), folds)
        round_ = np.arctan2(p[:, 0] - .7, p[:, 1])
        fall = np.sin(round_ * 10 + 1.5 * noise(p, [2.5, 2.5, 7], 11))
        folds = np.where(skirt, crease(fall, .3) * (.45 + .4 * step(np.abs(z - 18.5), 1, 5)), folds)
        folds = np.where(jacket, np.clip((g - .53) / .16, -1, 1) + .1, folds)
        front = (n[:, 1] > .1) & (y > 1)
        middle = np.interp(z, [12, 25, 33], [-.2, -.2, .1])
        edge = front & (np.abs(x - middle - .1) < .1) & (z < 31.5) & (z > 25)
        folds = np.where(edge & jacket, -1., folds)
        folds = np.where(skirt & (np.abs(z - 13.1) < .09), -.5, folds)
        wool = arm | skirt | jacket | (leg & (old[:, 2] > old[:, 0] - .03))
        new[wool] = mix(cloth(t, blue, folds, .06), rgb(150, 122, 92), .3 * step(z, 15, 12.2) * step(noise(p, 1.1, 21), -.3, .6))[wool]
        new = mix(new, ramp((g - .33) / .16 + .15, LEATHER), hide)
        near = dark(p, p[hide > .5], .5) * (wool & (hide < .5))
        new = mix(new, blue[0], .6 * near)
        # Two rows of brass buttons.
        for up in (31.1, 29.1, 27.1, 21.6, 19.4):
            for aside in (-1.35, 1.35):
                far = np.hypot(x - middle - aside, z - up)
                on = front & (jacket | skirt) & (hide < .5)
                new[on & (far < .5)] = blue[0]
                new[on & (far < .37)] = rgb(168, 122, 62)
                new[on & (np.hypot(x - middle - aside + .1, z - up - .12) < .18)] = rgb(244, 214, 150)

        pouch = body & (lo[:, 2] > 22.9) & (hi[:, 2] < 25.8) & (hi[:, 0] - lo[:, 0] < 4)
        new[pouch] = ramp((g - .32) / .16 + .3 * n[:, 2], LEATHER)[pouch]
        wrap = leg & ~wool
        new[wrap] = ramp((g - .42) / .17 + .1, [rgb(74, 56, 34), rgb(166, 142, 100), rgb(222, 202, 158)])[wrap]
        flask = body & (lo[:, 0] > 4.5) & (hi[:, 2] < 25) & (lo[:, 2] > 19)
        new[flask] = ramp((g - .52) / .2, [rgb(60, 52, 38), rgb(142, 126, 92), rgb(204, 188, 148)])[flask]
        sack = bag & (z < 32.2) & ~((old[:, 0] - old[:, 2] > .2) & (g < .4))
        new[sack] = ramp((g - .55) / .2 + .2 * n[:, 2], [rgb(66, 56, 36), rgb(150, 134, 96), rgb(208, 192, 148)])[sack]

        shell = head & (hi[:, 2] > 42.5)
        new[shell] = ramp((g - .34) / .16 + .3 * n[:, 2] - .05, [rgb(40, 44, 54), rgb(100, 112, 130), rgb(186, 196, 208)])[shell]
        face = head & ~shell & (old[:, 0] > .5)
        new[face] = skin(old, FACE)[face] * 1.06
        fist = np.isin(bone, [9, 15]) & (hi[:, 2] - lo[:, 2] < 4)
        new[fist] = skin(old, FACE)[fist] * 1.04
        boots(t, new, body & (hi[:, 2] < 7))
        rifle(t, new, bone >= 19)
        return new

    pack.paint(rule)
    thin(pack, .6)
    pack.stand(edit)


def settler(pack):
    """The Settler stands upright and looks ahead. Her shawl hangs in folds from its brooch."""
    TRUNK = [B[b] for b in ('spine_01', 'spine_02', 'spine_03', 'neck_01', 'Head', 'upperarm_l', 'lowerarm_l', 'hand_l',
                            'upperarm_r', 'lowerarm_r', 'hand_r')] + [19]

    def edit(row, clip, x):
        pack.turn(row, TRUNK, pack.J['spine_01'], [8, 0, 0])
        look(pack, row, 14)

    def rule(t):
        p, n, old, bone, lo, hi = (t[k] for k in ('p', 'n', 'old', 'bone', 'lo', 'hi'))
        g, new, (x, y, z) = grey(old), old.copy(), ahead(p)
        near = lambda *k: np.isin(t['near'], k)  # noqa: E731
        shawl = near(4, 97, *range(99, 127))
        d = p - np.array([1.9, 3.8, 32.6])
        fan = np.sin(np.arctan2(d[:, 2], np.hypot(d[:, 0], d[:, 1]) * np.sign(d[:, 0] + .01)) * 9 + 1.5 * noise(p, 3, 3))
        drop = np.sin(np.arctan2(p[:, 0], p[:, 1]) * 13 + 1.6 * noise(p, [2.5, 2.5, 6], 4))
        folds = np.where((z > 26) & (y > -2), .8 * crease(fan, .3), .65 * crease(drop, .3))
        new[shawl] = cloth(t, [rgb(70, 28, 24), rgb(146, 70, 56), rgb(200, 124, 100)], folds + .1, .07)[shawl]
        sack, roll_ = near(27) & (p[:, 2] < 31.2), near(27) & (p[:, 2] >= 31.2)
        bunch = crease(np.sin(np.arctan2(p[:, 0] - 2.6, p[:, 1] + 7) * 11 + 1.5 * noise(p, 2, 8)), .3) * step(z, 25, 30.5)
        red_ = (old[:, 0] - old[:, 1] > .2)
        new[sack] = ramp(np.where(red_, 0, (g - .42) / .16) + .5 * bunch + .15 * n[:, 2], [rgb(70, 50, 28), rgb(146, 112, 66), rgb(200, 166, 110)])[sack]
        new[roll_ & red_] = rgb(196, 184, 160)
        # Her veil: linen with soft folds. Blots of shade on it were dirt.
        veil = near(17) & (np.ptp(old, axis=1) < .16) & (g > .24) & ((p[:, 1] < -1.2) | (np.abs(p[:, 0] - .3) > 2.1) | (p[:, 2] < 36) | (p[:, 2] > 41.6))
        hang = crease(np.sin(1.5 * p[:, 2] + 2.4 * np.abs(p[:, 0] - .2) + 2.2 * noise(p, 2.6, 14)), .3)
        new[veil] = ramp(.45 * hang + .22 * n[:, 2] + .5 * np.clip((g - .62) / .2, -.5, .5) + .1, [rgb(128, 114, 96), rgb(208, 196, 174), rgb(244, 238, 222)])[veil]
        flesh = (np.isin(bone, [5, 6, 9, 15, 11, 12, 17, 18])) & (old[:, 0] - old[:, 2] > .22) & (old[:, 0] > .5) & (lo[:, 2] > 2.8)
        new[flesh] = skin(old, FACE, .4)[flesh] * 1.05
        # Her mouth was a pale smear.
        a, b = p[:, 0] - 1.33, p[:, 2] - 38.07
        mouth = (np.isin(bone, [5, 6]) & (p[:, 1] > 1.2)) * 1.
        new = mix(new, rgb(236, 176, 136), mouth * step(np.hypot(a / .85, b / .48), 1.15, .8))
        new = mix(new, rgb(182, 98, 82), mouth * step(np.hypot(a / .5, b / .18), 1.1, .8))
        new = mix(new, rgb(112, 52, 44), mouth * step(np.hypot(a / .5, b / .05), 1.1, .7))
        return new

    pack.paint(rule)
    pack.stand(edit)
    for s, hand in SETTLER_HANDS.items():
        pack.J[f'hand_{s}'] = hand.wrist
    pack.J['lowerarm_l'], pack.J['lowerarm_r'] = np.array([7.5, -1.1, 29.6]), np.array([-6.9, -3.3, 29.7])
    remake_settler(pack, pack.J)
    settler_clips(pack)


def scout(pack):
    """The Scout shades his eyes from the side, so that his lifted face shows."""
    def edit(row, clip, x):
        was = row.copy()
        keep = 1 if clip != 'strike' else 1 - step(x, 0, .15) + step(x, .85, 1)
        look(pack, row, 8 + 8 * keep, -6 * keep)
        if clip != 'march':
            head = row[B['Head'], :, :3]
            row[HAND['l'], :, 3] += head @ np.array([2.3, -.9, .9]) * keep
            pack.arm(row, was, 'l')

    def rule(t):
        p, n, old, bone, lo, hi = (t[k] for k in ('p', 'n', 'old', 'bone', 'lo', 'hi'))
        g, new, (x, y, z) = grey(old), old.copy(), ahead(p)
        on = lambda *k: np.isin(t['near'], k)  # noqa: E731
        kilt, tunic, legs, face = on(10, 11), on(5), on(12, 28), on(22)
        round_ = np.arctan2(p[:, 0] - 1.2, p[:, 1])
        ochre = [rgb(84, 50, 22), rgb(180, 126, 62), rgb(236, 194, 122)]
        pleat = crease(np.sin(round_ * 13 + 1.5 * noise(p, [2.5, 2.5, 6], 5)), .32)
        old_folds = np.clip((g - .5) / .17, -1, 1)
        # Gathered under the belt, open at the hem, and a woven band there.
        folds = .75 * pleat * (1.1 - .5 * step(z, 15, 22)) - .5 * step(z, 22.8, 24.4)
        new[kilt] = cloth(t, ochre, folds, .05)[kilt]
        top = np.where(old[:, 0] - old[:, 2] < .2, old_folds, .45 * old_folds) + .45 * crease(np.sin(z * 1.7 + 1.1 * np.abs(x - .5) + 1.4 * noise(p, 2.2, 13)), .3)
        new[tunic] = cloth(t, ochre, top, .05)[tunic]
        new[legs] = (skin(old, FACE, .6) * 1.02)[legs]
        dull = legs & (old[:, 0] - old[:, 2] < .2)
        new[dull] = FACE * .8
        new[face & (old[:, 0] - old[:, 2] > .2) & (old[:, 0] > .4)] = (skin(old, FACE, .6) * 1.1)[face & (old[:, 0] - old[:, 2] > .2) & (old[:, 0] > .4)]
        wool = [rgb(46, 48, 37), rgb(100, 102, 80), rgb(148, 149, 122)]
        cloak, hood = on(6, 9, 13, 16), on(14, 15)
        d = p - np.array([1.2, 1., 34.])
        fall = np.sin(np.arctan2(d[:, 0], -d[:, 1] - .6 * d[:, 2]) * 17 + 1.2 * noise(p, [3, 3, 8], 6))
        ring = np.sin((p[:, 2] + .45 * np.hypot(p[:, 0] - .7, p[:, 1] - 1)) * 3.6 + 1.5 * noise(p, 2, 7))
        new[cloak] = cloth(t, wool, .1 + .55 * crease(fall, .35) + .12 * noise(p, 1.6, 9), .06)[cloak]
        new[on(9, 16)] *= .62  # Its lining is in shade.
        new[hood] = cloth(t, wool, .75 * crease(ring, .3) + .1, .07)[hood]
        bags = bone == 21
        new[bags] = ramp((g - .25) / .08 + .3 * n[:, 2], LEATHER)[bags]
        return new

    pack.paint(rule)
    pack.stand(edit)
    for s, hand in SCOUT_HANDS.items():
        pack.J[f'hand_{s}'] = hand.wrist
    pack.J['lowerarm_l'], pack.J['lowerarm_r'] = np.array([8.9, 6.6, 35.0]), np.array([-6.4, -6.6, 29.2])
    remake_scout(pack, pack.J)
    scout_clips(pack)


TAU = 2 * np.pi
SKIN = [rgb(112, 64, 42), rgb(198, 140, 102), rgb(238, 190, 150)]


def grain(u, v, a, b, seed):
    """Noise over a patch, a bumps across and b down it, the same on its two long edges."""
    t = TAU * u
    return noise(np.stack([np.cos(t) * a / TAU, np.sin(t) * a / TAU, v * b], -1).reshape(-1, 3), 1., seed).reshape(u.shape)


def flat(tone):
    """A patch's colours from a rule for its lightness, -1 to 1."""
    def make(rule):
        def paint(u, v):
            s = rule(u, v)
            return ramp(s.ravel(), tone).reshape(*u.shape, 3)
        return paint
    return make


def bare(marks=()):
    """An arm or a leg of skin. `marks` are (where along it, how wide, how much darker)."""
    return flat(SKIN)(lambda u, v: .12 + .14 * grain(u, v, 5, 7, 2) + .07 * grain(u, v, 16, 30, 4)
                      - sum(d * np.exp(-((v - at_) / wide) ** 2) for at_, wide, d in marks))


def sandal(u, v):
    """A foot with straps over instep, toes and heel."""
    out = flat(SKIN)(lambda u, v: .1 + .12 * grain(u, v, 4, 6, 3) - .7 * (v > .86) * (np.abs(np.sin((u - .5) * 26)) < .22) * step(v, .86, .9)
                     + .3 * (v > .95))(u, v)
    m = np.abs(u - .5)
    strap = np.minimum.reduce([np.abs(v - .80), np.abs(v - .60 - .22 * m), np.abs(v - .40 + .3 * m), np.abs(v - .17 + .1 * m),
                               np.where((v > .38) & (v < .8), m * 1.6, 9)])
    lit = flat(LEATHER)(lambda u, v: .1 + .3 * grain(u, v, 8, 14, 6))(u, v)
    out = mix(out, out * .55, step(strap, .055, .03))
    return mix(out, lit, step(strap, .034, .026))


def sole(u, v):
    return flat([rgb(28, 18, 13), rgb(74, 48, 32), rgb(120, 84, 56)])(lambda u, v: .3 - .9 * step(v, .3, .6) + .3 * grain(u, v, 20, 3, 5))(u, v)


def bark(u, v):
    return flat([rgb(50, 33, 22), rgb(122, 88, 58), rgb(184, 146, 106)])(
        lambda u, v: .1 + .5 * grain(u, v, 8, 9, 4) + .35 * grain(u, v, 3, 14, 8) - .8 * np.exp(-((grain(u, v, 2, 7, 12) - .55) / .1) ** 2))(u, v)


ARM = [(.0, 1.25, 1.35), (.25, 1.22, 1.30), (.55, 1.10, 1.18), (.85, .92, .92), (1., .93, .95), (1.2, 1.02, .98), (1.45, .92, .84), (1.75, .68, .60), (2., .60, .48)]


def bare_arm(fig, level, s, J, hand, box, start=.25):
    """From inside the sleeve to the wrist. The forearm is flat the way the hand is."""
    a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
    limb(fig, level, (a, b, c), (B[f'upperarm_{s}'], B[f'lowerarm_{s}']), [r for r in ARM if r[0] >= start], [12, 6, 4][level], [10, 6, 4][level],
         box, hand.up, below=HAND[s])


def remake_scout(pack, J):
    fig = Figure(pack)
    # His old sleeves and arms, cut from the tunic where they leave the shoulder.
    old = {'l': (J['upperarm_l'], np.array([8.39, 6.94, 35.8]), (7, 8)), 'r': (J['upperarm_r'], np.array([-3.35, -8.09, 29.48]), (13, 14))}

    def cut(p, bones, part):
        gone = np.zeros(len(p), bool)
        for a, b, own in old.values():
            gone |= (np.isin(bones, own).sum(1) >= 2) | (np.isin(bones, own).any(1) & ((p - a) @ unit(b - a) > .6))
        return gone & (part == 5)
    fig.drop([0, 1, 2, 3, 8, 13, 15, 16, 17, 19, 27, 30, 31, 33], cut, far=[11, 15, 18, 24, 25, 26, 29, 32])
    fig.thin(0, {5: 310, 23: 160})
    fig.thin(1, {14: 310, 5: 150, 22: 150})
    fig.thin(2, {14: 66, 5: 32, 22: 66, 21: 10, 6: 40, 9: 40, 12: 32, 28: 32, 10: 40, 23: 22})
    # What hung under his old arms goes in to the chest, and the lining clear of the cloak.
    for k, (body, *_) in enumerate(fig.levels):
        p = body.v['p']
        mine = lambda n: np.unique(body.f[fig.part[k] == n])  # noqa: E731,B023
        c = mine(5)
        p[c, 0] = np.where(p[c, 0] > 5.6, 5.6 + .2 * (p[c, 0] - 5.6), p[c, 0])
        p[c, 1] = np.where(p[c, 1] < -4.2, -4.2 + .2 * (p[c, 1] + 4.2), p[c, 1])
        p[mine(9)] += [.4, .8, 1.][k] * body.v['n'][mine(9)] / 127.
    fig.settle(False)
    skin_ = fig.patch('arm', 72, 150, bare([(.42, .03, .25), (.0, .1, .5)]))
    hand_ = fig.patch('hand', 150, 72, hand_paint(SKIN))
    foot_ = fig.patch('foot', 72, 110, sandal)
    sole_ = fig.patch('sole', 90, 12, sole)
    calf_ = fig.patch('ankle', 64, 40, lambda u, v: mix(bare()(u, v), LEATHER[1] * (1 + .25 * grain(u, v, 8, 5, 5))[..., None],
                                                        step(np.minimum(np.abs(v - .22), np.abs(v - .36)), .07, .045)))
    ochre = [rgb(92, 56, 24), rgb(186, 132, 66), rgb(238, 196, 122)]
    sleeve_ = fig.patch('sleeve', 90, 64, flat(ochre)(lambda u, v: .05 + .55 * crease(np.sin(TAU * u * 7 + 2 * grain(u, v, 3, 3, 3)), .3) * (.4 + .6 * v)
                                                      + .12 * grain(u, v, 12, 9, 5) - 1.2 * (np.abs(v - .86) < .02) - 3. * (v > .97)))
    staff_ = fig.patch('staff', 34, 250, bark)
    line, wide = STAFF
    for level in range(3):
        for s, hand in SCOUT_HANDS.items():
            hand.make(fig, level, hand_, HAND[s])
            bare_arm(fig, level, s, J, hand, skin_)
            a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
            limb(fig, level, (a, b, c), (B[f'upperarm_{s}'], B[f'lowerarm_{s}']),
                 [(-.12, 1.25, 1.3), (.05, 1.62, 1.75), (.3, 1.62, 1.72), (.60, 1.80, 1.86), (.61, 1.45, 1.5)], [7, 4, 2][level], [14, 6, 4][level], sleeve_,
                 Z, above=4, folds=lambda t, a: .16 * np.sin(5 * a + 3 * t) * step(t, .1, .5))
            way = {'l': (-.05, 1), 'r': (-.8, .75)}[s]
            foot(fig, level, J[f'foot_{s}'], way, foot_, sole_, B[f'foot_{s}'], size=1.12)
            low, up = J[f'foot_{s}'] - Z * .6, J[f'foot_{s}'] + unit(J[f'calf_{s}'] - J[f'foot_{s}']) * 2.4
            fig.tube(level, [low, (low + up) / 2, up], [1.02, .90, .82], [1.02, .92, .84], X, [10, 6, 3][level], calf_,
                     [(B[f'foot_{s}'], [1, .4, 0]), (B[f'calf_{s}'], [0, .6, 1])], vs=[1, .5, 0])
        n = [9, 4, 3][level]
        t = np.linspace(0, 1, n)
        fig.tube(level, curve(line, n), np.interp(t, *wide), np.interp(t, *wide), X, [7, 4, 3][level], staff_, 20)
        top, way = line[-1], unit(line[-1] - line[-2])
        for k, (out, up, thick) in enumerate((([-.75, -.35, 0], 4.6, .34), ([.8, .45, 0], 3.7, .30))):
            out = np.array(out)
            fork = [top - way * .5, top + way * up * .45 + out * 1.1, top + way * up + out * 1.7]
            fig.tube(level, curve(fork, [5, 3, 2][level]), np.linspace(.42, thick * .8, [5, 3, 2][level]), np.linspace(.42, thick * .8, [5, 3, 2][level]), X,
                     [6, 4, 3][level], staff_, 20, part=(0, .55 * k, 1, .3))
    fig.finish()
    fig.light(['sleeve', 'arm', 'foot'], .22)
    print(pack.unit, fig.counts(), f'{fig.used.mean():.0%} of the sheet')
    return fig


STAFF = np.array([[-7.0, .35, 2.8], [-8.6, -2.3, 10], [-9.9, -4.6, 17], [-10.9, -6.6, 23], [-11.65, -8.2, 27.4], [-12.4, -10.1, 33], [-13., -11.7, 37.6]]), \
    ([0, .1, .5, 1], [.30, .36, .42, .40])
SCOUT_HANDS = {
    'r': Hand(False, STAFF[0][4], (-.75, -.45, -.25), STAFF[0][5] - STAFF[0][3], .43, 1.05),
    'l': Hand(True, (3.1, 5.0, 38.9), (-1, .18, .12), (.1, -1, -.25), .12, 1.05, curl=(4, 14, 12)),
}


UNITS = {'settler': settler, 'scout': scout, 'trench-infantry': trench, 'infantry': infantry}


def tip(x=0., y=0., z=0.):
    """A turn by some degrees: about z last."""
    return turned(np.radians([0, 0, z])) @ turned(np.radians([0, y, 0])) @ turned(np.radians([x, 0, 0]))


CROOK = np.array([[-8.3, 4.9, 2.8], [-8.75, 4.5, 9], [-8.3, 4.65, 16], [-8.95, 4.3, 23], [-8.8, 4.3, 29.2], [-9.2, 3.9, 33], [-9.0, 3.9, 36]]), \
    ([0, .15, .5, .9, 1], [.30, .38, .40, .46, .40])
SETTLER_HANDS = {
    'r': Hand(False, CROOK[0][4], (-.35, .9, .15), (0, 0, 1), .42, .92),
    'l': Hand(True, (2.7, 4.05, 31.2), (-1, .22, .12), (.12, .22, 1), .24, .92),
}
LINEN = [rgb(120, 100, 76), rgb(206, 190, 162), rgb(244, 234, 214)]


def drape(fig, level, name, size, tone, rows, folds, deep, J, columns, stripes=0, close=True):
    """A hanging cloth round both legs. `rows` lists (height, half its width, how far it reaches ahead, and behind), each a number or a rule
    of the angle, 0 ahead and to his left from there. Folds deepen down it."""
    n = columns[level]
    a = np.linspace(-np.pi, np.pi, n + 1)
    many = [len(rows), max(len(rows) - 2, 4), 3][level]
    part = np.linspace(0, len(rows) - 1, many)
    value = lambda q: np.broadcast_to(np.asarray(q(a) if callable(q) else q, float), a.shape)  # noqa: E731
    table = np.array([[value(q) for q in r] for r in rows])
    z, wide, front, back = (np.array([[np.interp(k, np.arange(len(rows)), table[:, j, i]) for i in range(n + 1)] for k in part]) for j in range(4))
    share = part / part[-1]
    wave = np.cos(folds * a + .9 * np.sin(2 * a + 1)) * (share ** .8 * deep)[:, None] * (1 if level < 2 else 0)
    c, s = np.cos(a), np.sin(a)
    bulge = (np.abs(c) ** 2.2 + np.abs(s) ** 2.2) ** (-1 / 2.2)
    P = np.stack([J['pelvis'][0] + s * bulge * (wide + wave), J['pelvis'][1] + c * bulge * (np.where(c > 0, front, back) + wave), z], -1)
    P[:, -1] = P[:, 0]

    def hold(p):
        """Hips above, then the thigh and the calf of the leg that is nearer there."""
        z = p[:, 2]
        far = {}
        for s in 'lr':
            line = np.array([J[f'foot_{s}'], J[f'calf_{s}'], J[f'thigh_{s}']])
            far[s] = np.hypot(p[:, 0] - np.interp(z, line[:, 2], line[:, 0]), p[:, 1] - np.interp(z, line[:, 2], line[:, 1]))
        left = step(far['r'] - far['l'], -3.5, 3.5)
        low = .85 * step(z, J['pelvis'][2], J['pelvis'][2] - 6)
        shin = step(z, J['calf_l'][2] + 2.5, J['calf_l'][2] - 3.5)
        return [(B['pelvis'], 1 - low), (B['thigh_l'], low * left * (1 - shin)), (B['calf_l'], low * left * shin),
                (B['thigh_r'], low * (1 - left) * (1 - shin)), (B['calf_r'], low * (1 - left) * shin)]

    def paint(u, v):
        t = TAU * u - np.pi
        w = np.cos(folds * t + .9 * np.sin(2 * t + 1))
        out = flat(tone)(lambda u, v: .62 * crease(w, .35) * (.35 + .65 * v) + .1 * grain(u, v, 9, 5, 3) + .05 * grain(u, v, 60, 40, 4)
                         + .22 * crease(np.sin(2 * folds * t + 4 * grain(u, v, 4, 2, 7)), .3) * (1 - v) - .8 * step(v, .08, 0) - .9 * (np.abs(v - .95) < .008))(u, v)
        if stripes:
            band = np.abs((u * stripes) % 1 - .5)
            out = mix(out, out * [.66, .52, .40], step(band, .17, .13))
        return out
    box = fig.patch(name, *size, paint)
    mid = np.stack([np.full(len(P), J['pelvis'][0]), np.full(len(P), J['pelvis'][1]), P[..., 2].mean(1)], 1)
    fig.grid(level, P, box, hold(P.reshape(-1, 3)), vs=share, inside=mid)
    if close and level < 2:  # Its inside, dark, a little above the hem.
        in_ = np.array([P[-1], P[-1] * [.9, .9, 1] + Z * 2.2, np.repeat(P[-1].mean(0)[None] + Z * 2.6, n + 1, 0)])
        fig.grid(level, in_, fig.patch('dark', 12, 12, lambda u, v: np.full((*u.shape, 3), tone[0] * .55)), hold(in_.reshape(-1, 3)), inside=P[-1].mean(0) + Z * 9)
    return P


def remake_settler(pack, J):
    fig = Figure(pack)
    skirts, tassels = [7, 8, 10, 11], range(99, 127)
    small = [k for k in np.unique(fig.part[0]).tolist() if (fig.part[0] == k).sum() < 11]
    fig.drop([1, 2, 3, 5, 6, 21, 31, 64, 69, 72, 78, 93, 94, 83, 101, *skirts, *small], far=[16, 15, 48, 51, 52, 63, 66, 71, 87, *tassels[::2]])
    fig.thin(0, {4: 770, 27: 440} | {k: 12 for k in tassels})
    fig.thin(1, {17: 330, 4: 320, 27: 150} | {k: 10 for k in tassels})
    fig.thin(2, {17: 130, 4: 120, 27: 60})
    fig.settle()
    skin_ = fig.patch('arm', 60, 110, bare([(.42, .03, .25)]))
    hand_ = fig.patch('hand', 150, 72, hand_paint(SKIN))
    foot_, sole_ = fig.patch('foot', 72, 110, sandal), fig.patch('sole', 90, 12, sole)
    calf_ = fig.patch('ankle', 64, 40, lambda u, v: mix(bare()(u, v), LEATHER[1] * (1 + .25 * grain(u, v, 8, 5, 5))[..., None],
                                                        step(np.minimum(np.abs(v - .22), np.abs(v - .36)), .07, .045)))
    linen = flat(LINEN)(lambda u, v: .1 + .6 * crease(np.sin(TAU * v * 4.5 + 2.6 * grain(u, v, 5, 3, 3)), .3) * step(v, 0, .3)
                                                         + .1 * grain(u, v, 12, 9, 5) - 1. * (np.abs(v - .90) < .012))
    sleeve_ = fig.patch('sleeve', 100, 110, lambda u, v: linen(u, v) * np.where(v > .955, .3, 1)[..., None])
    staff_ = fig.patch('staff', 34, 250, bark)
    strap_ = fig.patch('strap', 20, 90, flat(LEATHER)(lambda u, v: .15 + .35 * grain(u, v, 3, 12, 6) - .6 * step(np.abs(np.cos(TAU * u)), .82, .95)))
    line, wide = CROOK
    for level in range(3):
        drape(fig, level, 'gown', (300, 150), LINEN,
              [(28., 3.5, 2.9, 2.9), (25, 4.1, 3.5, 3.9), (21, 4.5, 4.4, 4.9), (16, 4.6, 5.8, 6.3), (11, 4.7, 7.2, 7.9), (7.4, 5.0, 8.2, 9.4), (5.2, 5.3, 8.8, 10.2)], 12, .42, J, [42, 19, 9])
        # The overskirt is wrapped: it hangs lowest at his left and behind, and rises to the right hip in front.
        hem = lambda k: (lambda a: 28.2 - (28.2 - (14.2 - 4.6 * np.cos(a - 2.0) + 3.4 * np.exp(-((a + .75) / .55) ** 2))) * k)  # noqa: E731
        drape(fig, level, 'wrap', (280, 130), [rgb(38, 44, 36), rgb(88, 95, 76), rgb(146, 152, 126)],
              [(hem(0), 3.75, 3.1, 3.1), (hem(.2), 4.4, 3.8, 4.2), (hem(.45), 4.95, 4.95, 5.5), (hem(.72), 5.2, 6.4, 7.0), (hem(1), 5.4, 7.6, 8.4)], 10, .36, J, [40, 18, 8], close=False)
        for s, hand in SETTLER_HANDS.items():
            hand.make(fig, level, hand_, HAND[s])
            a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
            upper, lower = B[f'upperarm_{s}'], B[f'lowerarm_{s}']
            limb(fig, level, (a, b, c), (upper, lower), [(1.3, .82, .74), (1.6, .68, .58), (1.85, .52, .44), (2., .50, .42)], [4, 3, 2][level], [10, 6, 4][level], skin_, hand.up,
                 below=HAND[s])
            limb(fig, level, (a, b, c), (upper, lower),
                 [(-.1, 1.2, 1.2), (.1, 1.5, 1.55), (.6, 1.42, 1.5), (1., 1.35, 1.4), (1.4, 1.3, 1.42), (1.66, 1.34, 1.55), (1.665, 1.1, 1.3), (1.60, .75, .8)], [12, 6, 4][level],
                 [14, 7, 4][level], sleeve_, Z, above=4, folds=lambda t, a: .13 * np.sin(9 * t + 2 * np.sin(a)) * step(t, .2, .6))
            way = {'l': (.05, 1), 'r': (-.22, 1)}[s]
            foot(fig, level, J[f'foot_{s}'], way, foot_, sole_, B[f'foot_{s}'], size=1.0, wide=.92)
            if level < 2:
                low, up = J[f'foot_{s}'] - Z * .6, J[f'foot_{s}'] + unit(J[f'calf_{s}'] - J[f'foot_{s}']) * 3.4
                fig.tube(level, [low, (low + up) / 2, up], [.86, .74, .86], [.88, .78, .92], X, [10, 5][level], calf_,
                         [(B[f'foot_{s}'], [1, .4, 0]), (B[f'calf_{s}'], [0, .6, 1])], vs=[1, .5, 0], caps=None)
        n = [12, 5, 3][level]
        t = np.linspace(0, 1, n)
        fig.tube(level, curve(line, n), np.interp(t, *wide), np.interp(t, *wide), X, [7, 4, 3][level], staff_, 20)
        g = SETTLER_HANDS['l']
        if level < 2:
            n = [15, 8][level]
            fig.tube(level, curve([[3.3, -6.3, 34.2], [3.3, -5., 36.3], [3.2, -3.2, 37.25], [3.2, -1.2, 37.15], [3.3, .7, 35.8], [3.2, 2.2, 34.3], g.grip + g.up * 1.1, g.grip, g.grip - g.up * 1.2,
                                          [2.3, 3.9, 28.6], [2.3, 3.2, 26.9]], n), np.full(n, .52), np.full(n, .13), X,
                     [6, 4][level], strap_, 4, caps=None)
    fig.finish()
    fig.light(['sleeve', 'gown', 'wrap', 'foot'], .16)
    print(pack.unit, fig.counts(), f'{fig.used.mean():.0%} of the sheet')


def settler_clips(pack):
    p, staff = Poser(pack, SETTLER_HANDS), CROOK[0][4]
    strap, one = SETTLER_HANDS['l'].grip, np.eye(3)
    walk = march(p, up=1.7, ahead=(3.4, 1.2), lean=-7, sway=.55, bob=.3, twist=4, nod=3)

    def rest(row, tail=0., pull=0.):
        """Her left hand keeps the strap, and the shawl's end swings."""
        m = row[B['spine_03']]
        p.free(row, 'l', pack.J['hand_l'] + [0, .1 * pull, -.35 * pull], tip(0, 0, -3 * pull))
        row[19] = about(m[:, :3] @ tip(tail), [5.5, -1, 31], at(m, [5.5, -1, 31]))

    def go(row, t):
        walk(row, t)
        k = keys([(0, 0), (.0625, 0), (.27, 1), (.48, 0), (1, 0)], t)[0]
        p.hold(row, [20], staff, tip(7 * k), staff + [0, .5 * k, 1.5 * k], [('r', 0)])
        rest(row, 6 + 5 * np.cos(2 * TAU * (t - .15)), np.cos(2 * TAU * (t - .1)))

    def blow(row, t):
        # She lifts her staff and drives its foot into the ground before her.
        p.body(row, keys([(0, 0, 0, 0), (.2, 0, -.8, -.1), (.35, 0, 1.2, -.9), (.5, 0, 1.2, -.8), (1, 0, 0, 0)], t), keys([(0, 0, 0, 0), (.2, 3, 0, 3), (.35, -5, 0, -4), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, 6, 0, 8), (.35, -10, 0, -12), (.5, -8, 0, -11), (1, 0, 0, 0)], t), keys([(0, 0, 0, 0), (.2, -2, 0, -6), (.35, 2, 0, 12), (.5, 2, 0, 12), (1, 0, 0, 0)], t))
        k = keys([(0, 0, 0), (.12, 0, 0), (.24, .8, 1.4), (.35, 1.8, 0), (.6, 1.8, 0), (.75, .8, 1.), (.9, 0, 0), (1, 0, 0)], t)
        p.leg(row, 'r', (0, k[0], k[1]))
        p.leg(row, 'l')
        place = keys([(0, *staff), (.21, -8.4, 4.5, 35.5), (.35, -7.2, 9.6, 28.9), (.38, -7.2, 9.6, 29.3), (.6, -7.2, 9.4, 29.2), (.75, -8, 7, 31.5), (.92, *staff), (1, *staff)], t)
        p.hold(row, [20], staff, turns([(0, one), (.21, tip(12)), (.35, tip(-3)), (.6, tip(-3)), (.92, one), (1, one)], t), place, [('r', 0)])
        rest(row, keys([(0, 0), (.2, -8), (.38, 14), (.55, -4), (.75, 3), (1, 0)], t)[0], keys([(0, 0), (.35, 1), (1, 0)], t)[0])

    down = fall(p, 7.6, -1)

    def drop(row, t):
        k = down(row, t)
        place = keys([(0, *staff), (.2, -9.6, 4, 28.5), (.64, -13.2, -9, 1.8), (1, -13.2, -9, 1.6)], t)
        p.hold(row, [20], staff, turns([(0, one), (.2, tip(4)), (.64, tip(82, -6, 14)), (1, tip(82, -6, 14))], t), place, [('r', 0)])
        rest(row, -10 * k)

    p.clip('march', 52, 1., go, True, stride=31.528)
    p.clip('strike', 72, 1.3, blow, hit=.35)
    p.clip('fall', 44, .7, drop)
    p.write(pack)


def scout_clips(pack):
    p, staff = Poser(pack, SCOUT_HANDS), STAFF[0][4]
    own = basis(SCOUT_HANDS['l'].ahead, SCOUT_HANDS['l'].up)
    to = lambda ahead, up: basis(ahead, up) @ own.T  # noqa: E731
    wrist = pack.J['hand_l']
    still, one = np.eye(3), np.eye(3)

    def worn(row, flow=0.):
        m = row[B['spine_03']]
        hang = between(m[:, :3], np.eye(3), .5)  # Cloth doesn't lean as far as he does.
        row[19] = about(hang @ tip(flow), pack.J['neck_01'], at(m, pack.J['neck_01']))
        row[21] = row[B['pelvis']]

    walk = march(p, ahead=(1.4, 5.5), lean=-6, twist=7)

    def go(row, t):
        side = walk(row, t)
        # The staff is lifted with the left foot, swings ahead and is set down again.
        k = keys([(0, 0), (.0625, 0), (.27, 1), (.48, 0), (1, 0)], t)[0]
        p.hold(row, [20], staff, tip(-9 * k, 2 * k), staff + [0, 2.4 * k, 1.9 * k], [('r', 0)])
        p.free(row, 'l', [9.6, 6.2 - 2.6 * side, 27.2 + .5 * side], to((-.45, .85, .1 - .15 * side), (.1, -.35, .9)))
        worn(row, -3 + 2.5 * np.cos(2 * TAU * (t - .1)))

    def blow(row, t):
        # He draws the staff up and back, steps in, and brings its fork down in front of him.
        p.body(row, keys([(0, 0, 0, 0), (.2, -.3, -1.5, -.7), (.35, .4, 3.0, -1.5), (.46, .4, 3.2, -1.8), (.75, 0, .8, -.6), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, 4, 0, 4), (.35, -8, 0, -12), (.46, -10, 0, -14), (.75, -2, 0, -3), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, 7, 0, 8), (.35, -13, 0, -46), (.46, -18, 0, -52), (.75, -5, 0, -14), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, -8, 0, -10), (.35, 12, 0, 50), (.46, 16, 0, 56), (.75, 4, 0, 14), (1, 0, 0, 0)], t))
        k = keys([(0, 0, 0), (.12, 0, 0), (.24, .7, 2.2), (.35, 2.4, 0), (.60, 2.4, 0), (.76, 1.1, 1.0), (.9, 0, 0), (1, 0, 0)], t)
        p.leg(row, 'l', (0, k[0], k[1]), (5 * k[1], 0, 0))
        k = keys([(0, 0), (.22, 0), (.35, 1), (.5, 1), (.8, 0), (1, 0)], t)[0]
        p.leg(row, 'r', (0, 1.2 * k, 1.5 * k), (-28 * k, 0, 0))
        place = keys([(0, *staff), (.1, -11, -7.5, 30.5), (.21, -7.6, -6.5, 38.5), (.29, -5, 2, 38.5), (.35, -2.6, 9.6, 31.5), (.45, -1.6, 9.4, 27),
                      (.6, -4.5, 6.5, 27.5), (.8, -10.2, -4.6, 29.5), (.93, *staff), (1, *staff)], t)
        turn = turns([(0, one), (.1, tip(4, 4)), (.21, tip(24, 12)), (.35, tip(-92, 6, 4)), (.45, tip(-110, 4, 6)), (.6, tip(-80, 6)), (.9, one), (1, one)], t)
        p.hold(row, [20], staff, turn, place, [('r', keys([(0, 0), (.21, -20), (.35, 0), (1, 0)], t)[0])])
        p.free(row, 'l', keys([(0, *wrist), (.2, 9.5, 7.5, 33), (.35, 11.5, -1.5, 28.5), (.46, 11.6, -2.6, 28), (.7, 10.5, 4.5, 31), (.93, *wrist), (1, *wrist)], t),
               turns([(0, still), (.2, to((-.2, .9, .2), (0, -.3, .95))), (.35, to((.5, .2, -.8), (.2, .9, .3))), (.5, to((.5, .2, -.8), (.2, .9, .3))),
                      (.7, to((-.2, .9, .2), (0, -.3, .95))), (.93, still), (1, still)], t))
        worn(row, keys([(0, 0), (.2, 3), (.36, -12), (.5, -4), (.65, 3), (1, 0)], t)[0])

    down = fall(p, 7.2)

    def drop(row, t):
        k = down(row, t)
        place = keys([(0, *staff), (.15, -11.4, -8, 28), (.4, -13.4, -9, 20), (.66, -15, -12, 2.6), (1, -15, -12, 2.6)], t)
        turn = turns([(0, one), (.15, tip(3)), (.66, tip(66, -14, 10)), (1, tip(66, -14, 10))], t)
        p.hold(row, [20], staff, turn, place, [('r', 0)])
        p.free(row, 'l', keys([(0, *wrist), (.2, 9, 8, 36), (.45, 12.5, 5.5, 34.5), (.72, 14.0, -3.2, 33.5), (1, 14.0, -3.4, 33)], t),
               turns([(0, still), (.45, to((.4, .8, .3), (-.2, -.2, .9))), (.72, to((.9, -.1, .3), (-.1, .2, .9))), (1, to((.9, -.1, .3), (-.1, .2, .9)))], t))
        worn(row, -14 * k)

    p.clip('march', 48, .9, go, True, stride=35.94)
    p.clip('strike', 64, 1.1, blow, hit=.35)
    p.clip('fall', 44, .7, drop)
    p.write(pack)


def build(unit, folder):
    pack = Pack(unit, SOURCE, ROOT)
    UNITS[unit](pack)
    pack.write(folder)
    roll.repair(folder)
    data, listed = idle.made(folder, unit)
    (folder / 'poses.f32').write_bytes(data.tobytes())
    (folder / 'manifest.json').write_text(idle.json.dumps(listed, sort_keys=True) + '\n')


def main():
    names = [a for a in sys.argv[1:] if a != '--check'] or list(UNITS)
    for unit in names:
        real = ROOT / f'assets/tabletop/unit-{unit}'
        if '--check' not in sys.argv:
            build(unit, real)
            continue
        with tempfile.TemporaryDirectory() as t:
            folder = Path(t) / real.name
            build(unit, folder)
            for f in folder.iterdir():
                if f.read_bytes() != (real / f.name).read_bytes():
                    sys.exit(f'{real.name}/{f.name} is not what this script makes')
        print(unit, 'is what this script makes')


if __name__ == '__main__':
    main()
