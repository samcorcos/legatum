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
        was = row.copy()
        pack.turn(row, TRUNK, pack.J['spine_01'], [8, 0, 0])
        look(pack, row, 14)
        pack.turn(row, [HAND['l']], pack.J['hand_l'], [0, 40, 0])
        row[HAND['l'], :, 3] += row[B['spine_03'], :, :3] @ np.array([-.1, -.5, .5])
        row[HAND['r']] = was[HAND['r']]
        for s in 'lr':
            pack.arm(row, was, s)

    def rule(t):
        p, n, old, bone, lo, hi = (t[k] for k in ('p', 'n', 'old', 'bone', 'lo', 'hi'))
        g, new, (x, y, z) = grey(old), old.copy(), ahead(p)
        red = (old[:, 0] - old[:, 1] > .14) & (old[:, 1] - old[:, 2] < .16) & (old[:, 0] < .78)
        shawl = red & (bone != 0) & (hi[:, 2] < 38) & (hi[:, 0] > 4) & ~np.isin(bone, [9, 15, 11, 12, 17, 18, 20])
        d = p - np.array([1.9, 3.8, 32.6])
        fan = np.sin(np.arctan2(d[:, 2], np.hypot(d[:, 0], d[:, 1]) * np.sign(d[:, 0] + .01)) * 9 + 1.5 * noise(p, 3, 3))
        drop = np.sin(np.arctan2(p[:, 0], p[:, 1]) * 13 + 1.6 * noise(p, [2.5, 2.5, 6], 4))
        folds = np.where((z > 26) & (y > -2), .8 * crease(fan, .3), .65 * crease(drop, .3))
        new[shawl] = cloth(t, [rgb(70, 28, 24), rgb(146, 70, 56), rgb(200, 124, 100)], folds + .5 * np.clip((g - .4) / .15, -1, 1), .07)[shawl]
        green = (lo[:, 2] > 7.5) & (hi[:, 2] < 28.5) & (hi[:, 2] - lo[:, 2] > 15) & (old[:, 1] > old[:, 0] - .08) & (g < .5)
        new[green] = ramp((g - .32) / .12 + .3 * crease(drop, .3), [rgb(44, 49, 40), rgb(96, 101, 82), rgb(152, 156, 132)])[green]
        stripe = (lo[:, 1] < -9) & (old[:, 2] > old[:, 0] + .01)
        new[stripe] = old[stripe] * [.82, .93, 1.06]
        # The inside of a sleeve, and of the skirt, is in shade.
        for side in 'lr':
            a, b = pack.J[f'lowerarm_{side}'], pack.J[f'hand_{side}']
            along = np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)[:, None]
            inner = np.isin(bone, [8, 14]) & (old.min(1) > .3) & (((p - a - along * (b - a)) * n).sum(1) < 0)
            new[inner] = old[inner] * [.5, .45, .42]
        flesh = (np.isin(bone, [5, 6, 9, 15, 11, 12, 17, 18])) & (old[:, 0] - old[:, 2] > .22) & (old[:, 0] > .5) & (lo[:, 2] > 2.8)
        new[flesh] = skin(old, FACE, .4)[flesh] * 1.05
        # Her mouth was a pale smear.
        a, b = p[:, 0] - 1.33, p[:, 2] - 38.07
        mouth = (np.isin(bone, [5, 6]) & (p[:, 1] > 1.2)) * 1.
        new = mix(new, rgb(236, 176, 136), mouth * step(np.hypot(a / .85, b / .48), 1.15, .8))
        new = mix(new, rgb(182, 98, 82), mouth * step(np.hypot(a / .5, b / .18), 1.1, .8))
        new = mix(new, rgb(112, 52, 44), mouth * step(np.hypot(a / .5, b / .05), 1.1, .7))
        new[bone == 20] = ramp((g - .3) / .1, [rgb(56, 38, 26), rgb(124, 90, 60), rgb(180, 142, 104)])[bone == 20]
        return new

    pack.paint(rule)
    pack.stand(edit)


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
        share = old[:, 2] / np.maximum(old[:, 0], .01)
        head = np.isin(bone, [5, 6]) & (lo[:, 2] > 32)
        warm = (old[:, 0] - old[:, 2] > .2) & (old[:, 0] > .4)
        kilt = (hi[:, 2] < 25.3) & (lo[:, 2] > 13.5) & (hi[:, 2] - lo[:, 2] > 8)
        yarn = np.where(kilt | (hi[:, 2] - lo[:, 2] > 12), step(share, .45, .4), 0.) * ~np.isin(bone, [9, 15, 19, 20, 21]) * (warm & ~head)
        limb = np.where(warm & ((bone != 4) | (z > 24)) & ~np.isin(bone, [19, 20, 21]), 1 - yarn, 0.)
        limb = np.where((lo[:, 1] < -6) & (bone == 4), 0, limb)  # His hat.
        pleat = crease(np.sin(np.arctan2(p[:, 0] - 1.2, p[:, 1]) * 12 + 1.4 * noise(p, [2, 2, 5], 5)), .3)
        ochre = [rgb(92, 56, 24), rgb(186, 132, 66), rgb(238, 196, 122)]
        new = mix(new, cloth(t, ochre, np.clip((g - .5) / .17, -1, 1) * .75 + .4 * pleat * kilt, .03), yarn)
        new = mix(new, skin(old, FACE, .6) * 1.1, limb)
        wool = [rgb(46, 48, 37), rgb(100, 102, 80), rgb(148, 149, 122)]
        cloak = (hi[:, 1] - lo[:, 1] > 9) & (hi[:, 0] - lo[:, 0] > 9) & (old[:, 1] > old[:, 0] - .07) & (bone != 0)
        fall = np.sin(np.arctan2(p[:, 0] - 1.2, -p[:, 1] - 1 + .6 * (34 - z)) * 16 + 1.2 * noise(p, [3, 3, 8], 6))
        hood = cloak & (hi[:, 2] > 35.5) & (lo[:, 2] > 28.5)
        ring = np.sin((p[:, 2] + .45 * np.hypot(p[:, 0] - .7, p[:, 1] - 1)) * 3.6 + 1.5 * noise(p, 2, 7))
        new[cloak] = cloth(t, wool, .7 * np.clip((g - .33) / .14, -1, 1) + .2 * crease(fall, .3), .05)[cloak]
        new[hood] = cloth(t, wool, .75 * crease(ring, .3) + .1, .07)[hood]
        bags, staff = bone == 21, bone == 20
        new[bags] = ramp((g - .25) / .08 + .3 * n[:, 2], LEATHER)[bags]
        new[staff] = ramp((g - .28) / .1, [rgb(56, 38, 26), rgb(120, 88, 60), rgb(176, 140, 104)])[staff]
        return new

    pack.paint(rule)
    pack.stand(edit)


UNITS = {'settler': settler, 'scout': scout, 'trench-infantry': trench, 'infantry': infantry}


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
