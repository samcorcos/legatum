#!/usr/bin/env python3
"""The 3D map's Settler, Scout, Trench Infantry and Infantry, reworked from the packs as first shipped.

    python3 tools/art/tabletop/units/civil_modern.py [UNIT ...]            write assets/tabletop/unit-<unit>/
    python3 tools/art/tabletop/units/civil_modern.py --check [UNIT ...]    make them again elsewhere and compare every byte

It reads its input from Git at SOURCE, needs NumPy and Pillow (made with 1.26.4 and 10.2.0), then runs roll.py, walk.py and idle.py. Infantry and Scout also run steps.py and rests/guns.py.
kit.py turns the old figure and paints it in space. figure.py takes its hands, arms, feet, clothes and weapons off and makes new ones, and poses the clips.
Axes: x east, y south, z up. A figure faces +y, so his left is +x."""
import hashlib, sys, tempfile
from pathlib import Path
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import B, Pack, idle, mix, noise, rgb, step  # noqa: E402
from figure import X, Y, Z, Along, Figure, Hand, Poser, about, at, basis, between, curve, drop_forward, elbow, fall, first_hit, foot, hand_paint, join, keys, limb, march, tuck, turned, turns, unit  # noqa: E402
import roll, walk  # noqa: E402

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


def infantry(pack):
    """The Infantry: an American rifleman of 1944 with an M1 rifle, a grenade ready beside his head, olive drab and pale webbing."""
    J = pack.J

    def edit(row, clip, x):
        look(pack, row, 24)

    def rule(t):
        p, n, old, bone, lo, hi = (t[k] for k in ('p', 'n', 'old', 'bone', 'lo', 'hi'))
        g, new, (x, y, z) = grey(old), old.copy(), ahead(p)
        olive = [rgb(40, 43, 28), rgb(110, 114, 78), rgb(176, 176, 132)]
        drab = [rgb(38, 39, 27), rgb(98, 98, 68), rgb(158, 154, 114)]
        web = [rgb(84, 68, 40), rgb(186, 164, 114), rgb(236, 218, 170)]
        body = bone < 19
        arm = np.isin(bone, [4, 7, 8, 13, 14]) & (hi[:, 0] - lo[:, 0] < 8) & (lo[:, 1] > -7)
        leg = (lo[:, 2] < 6) & (hi[:, 2] > 15) & (hi[:, 2] < 23)
        head = np.isin(bone, [5, 6]) & (lo[:, 2] > 33)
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
        folds = np.where(jacket, .42 * old_folds + .3 * crease(np.sin(1.5 * z + 1.2 * np.abs(x) + 2 * noise(p, 2.4, 13)), .3) * step(z, 33, 29), folds)
        wool = arm | leg | skirt | flap | jacket
        new[wool] = cloth(t, olive, folds)[wool]
        new[leg] = cloth(t, drab, folds)[leg]

        # Webbing: two braces, a belt, pouches and gaiters.
        brace = np.minimum(np.abs(x - np.interp(z, [25, 33.8], [-2.17, -2.66])), np.abs(x - np.interp(z, [25, 33.6], [1.44, 2.77])))
        strap = jacket & (n[:, 1] > -.2) & (y > 0) & (brace < .16) & (z > 25)
        belt = jacket & (z < 25.3) & (z > 23.7)
        gaiter = leg & (z < 7.9)
        lit = np.clip((g - .6) / .22, -1, 1) + .2 * n[:, 2]
        canvas = strap | belt | pouch | can
        new[canvas] = ramp(lit, web)[canvas]
        new[strap] = olive[0]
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
        new[face] = mix(skin(old, FACE) * 1.06, ramp((g - .56) / .3, SKIN), np.full(len(p), .6))[face]
        return new

    pack.paint(rule)
    pack.stand(edit)
    take(pack, INFANTRY_HANDS, {'l': (.8, -.9, -.2), 'r': (-.8, -.5, -.7)})
    remake_infantry(pack, pack.J)
    infantry_clips(pack)


def trench(pack):
    """The Trench Infantry: a French infantryman of 1916 in horizon blue, with a Lebel rifle and its long needle of a bayonet. One hand is on his pack's strap."""
    J = pack.J

    def edit(row, clip, x):
        look(pack, row, 27, 4)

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
        strap = step(old[:, 0] - old[:, 2], .1, .22) * (jacket & (z < 33.9))
        hide = strap * (z < 25.4)

        folds = np.zeros(len(p))
        for side, hand in (('l', 1), ('r', -1)):
            mine = np.sign(p[:, 0] - .7) == hand
            folds = np.where(arm & mine, .6 * bends(t, J, f'upperarm_{side}', f'lowerarm_{side}', f'hand_{side}', 1.4, 2)
                             + .5 * bends(t, J, 'spine_03', f'upperarm_{side}', f'lowerarm_{side}', 1.4, 4), folds)
        round_ = np.arctan2(p[:, 0] - .7, p[:, 1])
        fall = np.sin(round_ * 10 + 1.5 * noise(p, [2.5, 2.5, 7], 11))
        folds = np.where(skirt, crease(fall, .3) * (.45 + .4 * step(np.abs(z - 18.5), 1, 5)), folds)
        folds = np.where(jacket, np.where(strap > .2, 0, .42 * np.clip((g - .53) / .16, -1, 1)) + .3 * crease(np.sin(1.4 * z + 1.1 * np.abs(x) + 2 * noise(p, 2.4, 13)), .3) * step(z, 33, 29) + .05, folds)
        front = (n[:, 1] > .1) & (y > 1)
        middle = np.interp(z, [12, 25, 33], [-.2, -.2, .1])
        edge = front & (np.abs(x - middle - .1) < .1) & (z < 31.5) & (z > 25)
        folds = np.where(edge & jacket, -1., folds)
        folds = np.where(skirt & (np.abs(z - 13.1) < .09), -.5, folds)
        wool = arm | skirt | jacket | (leg & (old[:, 2] > old[:, 0] - .03))
        new[wool] = mix(cloth(t, blue, folds, .06), rgb(150, 122, 92), .3 * step(z, 15, 12.2) * step(noise(p, 1.1, 21), -.3, .6))[wool]
        new = mix(new, ramp((g - .33) / .16 + .15, LEATHER), hide)
        near = dark(p, p[hide > .5], .5) * (wool & (hide < .5))
        near = np.maximum(near, .8 * (jacket & (y > 0)) * step(np.minimum(np.abs(p[:, 0] - 3.5), np.abs(p[:, 0] + 1.9)), .6, .35))
        new = mix(new, blue[0], .6 * near)
        # Two rows of brass buttons.
        for up in (31.1, 29.1, 27.1, 21.6, 19.4):
            for aside in (-1.35, 1.35):
                far = np.hypot(x - middle - aside, z - up)
                on = front & (jacket | skirt) & (hide < .5)
                new[on & (far < .38)] = blue[0]
                new[on & (far < .29)] = rgb(150, 112, 62)
                new[on & (np.hypot(x - middle - aside + .08, z - up - .09) < .12)] = rgb(226, 194, 132)

        pouch = body & (lo[:, 2] > 22.9) & (hi[:, 2] < 25.8) & (hi[:, 0] - lo[:, 0] < 4)
        new[pouch] = ramp((g - .32) / .16 + .3 * n[:, 2], LEATHER)[pouch]
        flask = body & (lo[:, 0] > 4.5) & (hi[:, 2] < 25) & (lo[:, 2] > 19)
        new[flask] = ramp((g - .52) / .2, [rgb(60, 52, 38), rgb(142, 126, 92), rgb(204, 188, 148)])[flask]
        sack = bag & (z < 32.2) & ~((old[:, 0] - old[:, 2] > .2) & (g < .4))
        new[sack] = ramp((g - .55) / .2 + .2 * n[:, 2], [rgb(66, 56, 36), rgb(150, 134, 96), rgb(208, 192, 148)])[sack]

        shell = head & (hi[:, 2] > 42.5)
        new[shell] = ramp((g - .34) / .16 + .3 * n[:, 2] - .05, [rgb(40, 44, 54), rgb(100, 112, 130), rgb(186, 196, 208)])[shell]
        face = head & ~shell & (old[:, 0] > .5)
        new[face] = mix(skin(old, FACE) * 1.06, ramp((g - .56) / .3, SKIN), np.full(len(p), .6))[face]
        return new

    pack.paint(rule)
    pack.stand(edit)
    take(pack, TRENCH_HANDS, {'l': (.7, -.4, -1.), 'r': (-.7, -.8, -.4)})
    remake_trench(pack, pack.J)
    trench_clips(pack)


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
        veil = near(17) & (np.ptp(old, axis=1) < np.where((p[:, 1] < -1.2) | (p[:, 2] > 41.2), .5, np.where(p[:, 2] < 37.5, .16, .27))) & (g > np.where((p[:, 1] < -1.2) | (p[:, 2] > 41.2), .1, .3)) & ((p[:, 1] < -1.2) | (np.abs(p[:, 0] - .3) > 2.1) | (p[:, 2] < 36) | (p[:, 2] > 41.6))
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
    fig.drop([0, 1, 2, 3, 8, 13, 15, 16, 17, 19, 27, 30, 31, 33], cut, far=[9, 11, 15, 18, 24, 25, 26, 29, 32])
    fig.thin(0, {5: 310, 23: 160})
    fig.thin(1, {14: 310, 5: 150, 22: 150})
    fig.thin(2, {14: 62, 5: 30, 22: 62, 21: 10, 6: 36, 12: 28, 28: 28, 10: 36, 23: 18})
    # A second sheet lay just under his hood and came through it when his arm swung back.
    for k, (body, *_) in enumerate(fig.levels):
        hood = body.f[fig.part[k] == 14]
        middle, out = body.v['p'][hood].mean(1), body.v['n'][hood].mean(1) / 127.
        out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-6)
        far, over = first_hit(middle + .01 * out, out, body.v['p'], hood, .5)[:2]
        gone = np.zeros(len(body.f), bool)
        alike, inward = (out * out[over]).sum(1), (out * (middle - [1.2, 0, 31])).sum(1) < 0
        gone[fig.part[k] == 14] = np.isfinite(far) & ((alike > .3) | (alike < -.3) & inward)  # The sheet, and lining that lay on top of the cloth.
        body.f, fig.part[k] = body.f[~gone], fig.part[k][~gone]
    # What hung under his old arms goes in to the chest, and the lining clear of the cloak.
    for k, (body, *_) in enumerate(fig.levels):
        p = body.v['p']
        mine = lambda n: np.unique(body.f[fig.part[k] == n])  # noqa: E731,B023
        c = mine(5)
        arms = np.isin(body.h[c, :4], [B[f'{n}_{q}'] for n in ('upperarm', 'lowerarm', 'hand') for q in 'lr'])
        body.h[c, :4] = np.where(arms, B['spine_03'], body.h[c, :4])  # His tunic stays on his chest when an arm swings.
        p[c, 0] = np.where(p[c, 0] > 5.6, 5.6 + .2 * (p[c, 0] - 5.6), p[c, 0])
        p[c, 1] = np.where(p[c, 1] < -4.2, -4.2 + .2 * (p[c, 1] + 4.2), p[c, 1])
        p[mine(9)] += [.4, .8, 0][k] * body.v['n'][mine(9)] / 127.
        if k == 1:  # The middle hood sits a little inside the near one, so that no fold of its own shades it.
            h = mine(14)
            p[h] = [1.2, 0, 0] + (p[h] - [1.2, 0, 0]) * [.91, .91, 1] - Z * .55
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
    many = [len(rows), len(rows), 3][level]
    part = np.linspace(0, len(rows) - 1, many)
    value = lambda q: np.broadcast_to(np.asarray(q(a) if callable(q) else q, float), a.shape)  # noqa: E731
    table = np.array([[value(q) for q in r] for r in rows])
    z, wide, front, back = (np.array([[np.interp(k, np.arange(len(rows)), table[:, j, i]) for i in range(n + 1)] for k in part]) for j in range(4))
    share = part / part[-1]
    wave = np.cos(folds * a + .9 * np.sin(2 * a + 1)) * (share ** .8 * deep)[:, None] if level == 0 else -(share ** .8 * deep)[:, None]  # The coarser copies keep to the bottom of the folds.
    c, s = np.cos(a), np.sin(a)
    bulge = (np.abs(c) ** 2.2 + np.abs(s) ** 2.2) ** (-1 / 2.2)
    P = np.stack([J['pelvis'][0] + s * bulge * (wide + wave), J['pelvis'][1] + c * bulge * (np.where(c > 0, front, back) + wave), z], -1)
    P[:, -1] = P[:, 0]

    def hold(p):
        """Her hips, and a little below them the thigh and the calf of the leg on that side, so that the hem swings ahead on one side and back on the
        other. Held by the legs alone, it would close round each as they pass one another."""
        z = p[:, 2]
        left = step(p[:, 0] - J['pelvis'][0], -3.2, 3.2)
        low = .4 * step(z, J['pelvis'][2], J['pelvis'][2] - 9)
        shin = step(z, J['calf_l'][2] + 5.5, J['calf_l'][2] - 6)  # Cloth bends over a knee in a long curve.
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
    if close and not level:  # Its inside, dark, a little above the hem.
        in_ = np.array([P[-1], P[-1] * [.9, .9, 1] + Z * 2.2, np.repeat(P[-1].mean(0)[None] + Z * 2.6, n + 1, 0)])
        fig.grid(level, in_, fig.patch('dark', 12, 12, lambda u, v: np.full((*u.shape, 3), tone[0] * .55)), hold(in_.reshape(-1, 3)), inside=P[-1].mean(0) + Z * 9)
    return P


def remake_settler(pack, J):
    fig = Figure(pack)
    skirts, tassels = [7, 8, 10, 11], range(99, 127)
    small = [k for k in np.unique(fig.part[0]).tolist() if (fig.part[0] == k).sum() < 11]
    fig.drop([1, 2, 3, 5, 6, 21, 31, 64, 69, 72, 78, 93, 94, 83, 101, *skirts, *small], far=[16, 15, 48, 51, 52, 63, 66, 71, 87, *tassels[::2]])
    middle = fig.levels[1][0]
    place = np.unique(middle.v['p'].round(2), axis=0, return_inverse=True)[1].ravel()[middle.f]
    alone = (np.bincount(place.ravel())[place] == 1).all(1) & (middle.v['p'][middle.f][..., 2].max(1) < 28)  # Scraps of the old skirts: a knee carried one out through the new.
    keep = ~np.isin(fig.part[1], tassels[::2]) & ~alone
    middle.f, fig.part[1] = middle.f[keep], fig.part[1][keep]
    fig.thin(0, {4: 710, 27: 390} | {k: 12 for k in tassels})
    fig.thin(1, {4: 460, 27: 130} | {k: 10 for k in tassels})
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
        # The overskirt is wrapped: it hangs lowest at his left and behind, and rises to the right hip in front.
        hem = lambda k: (lambda a: 28.2 - (28.2 - (14.2 - 4.6 * np.cos(a - 2.0) + 3.4 * np.exp(-((a + .75) / .55) ** 2))) * k)  # noqa: E731
        under = lambda z, q: (lambda a: q - 1.2 * step(z, hem(1)(a) - .5, hem(1)(a) + 2.5))  # noqa: E731,B023  # Clear of it where it covers her gown.
        # Its hem clears the ankles and is narrower than a step, or seen from above it hides every step she takes.
        drape(fig, level, 'gown', (300, 150), LINEN,
              [(z, *(under(z, q) for q in wide)) for z, *wide in ((28., 3.5, 2.9, 2.9), (23, 4.3, 3.95, 4.4), (19, 4.55, 4.95, 5.45), (16.2, 4.6, 5.75, 6.25), (13.4, 4.65, 5.91, 6.59),
                                                                  (10.6, 4.75, 6.46, 7.25), (7., 5.3, 7.2, 8.6))], 12, .42, J, [42, 15, 9])
        drape(fig, level, 'wrap', (280, 130), [rgb(38, 44, 36), rgb(88, 95, 76), rgb(146, 152, 126)],
              [(hem(0), 3.75, 3.1, 3.1), (hem(.2), 4.4, 3.8, 4.2), (hem(.45), 4.95, 4.95, 5.5), (hem(.72), 5.2, 6.4, 7.0), (hem(1), 5.4, 7.6, 8.4)], 10, .36, J, [40, 16, 8], close=False)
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
    # For tidy(): the loose belt ends in the two nearer copies, and where the gown starts (its lining follows it).
    first = [0, sum(len(s.v) for s in fig.levels[0])]
    pack.ends = [(first[k] + np.unique(fig.levels[k][0].f[fig.part[k] == end]), up) for end, up in ((51, .6), (66, .65)) for k in (0, 1)]
    pack.gown = len(fig.levels[0][0].v)
    fig.finish()
    fig.light(['sleeve', 'gown', 'wrap', 'foot'], .16)
    print(pack.unit, fig.counts(), f'{fig.used.mean():.0%} of the sheet')


def tidy(pack, folder):
    """The last touches to the Settler. They move only these corners: made any earlier, tuck() would fit the coarser copies to them anew."""
    v = np.frombuffer((folder / 'mesh.v').read_bytes(), pack.v.dtype).copy()
    for corners, up in pack.ends:  # They hung in the air below the two straps.
        v['p'][corners, 2] += up
    # The dark lining followed each fold of the hem and came through as black patches. It hangs inside the nearest folds instead, clear of
    # the cloth by a tenth or more in every pose.
    n = 43
    gown = v['p'][pack.gown:][:7 * n].reshape(7, n, 3).astype(float)
    hem, above = gown[-1], gown[-2]
    lining = pack.gown + 7 * n
    middle = pack.J['pelvis'][:2]
    for row, by, at in ((0, .35, hem), (1, .4, hem + (above - hem) * (2.2 / (above - hem)[:, 2:]))):
        way = at[:-1, :2] - middle
        far = np.hypot(*way.T)
        least = np.min([np.roll(far, k) for k in range(-2, 3)], 0) - by
        ring = np.c_[middle + way * (least / far)[:, None], at[:-1, 2]]
        v['p'][lining + row * n:][:n] = np.r_[ring, ring[:1]]
    (folder / 'mesh.v').write_bytes(v.tobytes())
    listed = idle.json.loads((folder / 'manifest.json').read_text())
    listed['sha256']['mesh.v'] = hashlib.sha256(v.tobytes()).hexdigest()
    (folder / 'manifest.json').write_text(idle.json.dumps(listed, sort_keys=True) + '\n')


def settler_clips(pack):
    p, staff = Poser(pack, SETTLER_HANDS), CROOK[0][4]
    strap, one = SETTLER_HANDS['l'].grip, np.eye(3)
    walk = march(p, lean=-11, sway=1.1, bob=.9, twist=11, nod=3, low=0)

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

    down = fall(p, 14, -1, lie=66, feet=7)  # She comes to rest against the bundle on her back.

    def drop(row, t):
        k = down(row, t)
        for s in 'lr':  # Her feet come together under the hem and go down with it.
            J = pack.J[f'foot_{s}']
            now, under = at(row[B[f'foot_{s}']], J), at(row[B['pelvis']], J * [.6, .3, 1] + [0, 0, 1.2])
            p.leg(row, s, now + (under - now) * step(t, .2, .6) - J, np.array([62, 0, 0]) * step(t, .2, .62))
        place = keys([(0, *staff), (.2, -9.6, 3.6, 31), (.4, -11.6, -1.5, 21), (.64, -13.2, -9, 3.6), (1, -13.2, -9, 3.4)], t)
        p.hold(row, [20], staff, turns([(0, one), (.2, tip(4)), (.64, tip(82, -6, 14)), (1, tip(82, -6, 14))], t), place, [('r', 0)])
        rest(row, -10 * k)

    p.clip('march', 48, 1., go, True, stride=31.528)
    p.clip('strike', 72, 1.3, blow, hit=.35)
    p.clip('fall', 44, .7, drop)
    p.write(pack)


def scout_clips(pack):
    p, staff = Poser(pack, SCOUT_HANDS), STAFF[0][4]
    own = basis(SCOUT_HANDS['l'].ahead, SCOUT_HANDS['l'].up)
    to = lambda ahead, up: basis(ahead, up) @ own.T  # noqa: E731
    wrist = pack.J['hand_l']
    still, one = np.eye(3), np.eye(3)

    def worn(row, flow=0., down=0.):
        m = row[B['spine_03']]
        hang = between(m[:, :3], np.eye(3), .5 * (1 - down))  # Cloth doesn't lean as far as he does, until it lies on his back.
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
        p.free(row, 'l', keys([(0, *wrist), (.2, 11.3, 10.6, 31.1), (.35, 12.8, 7.8, 25.7), (.46, 12.8, 7.6, 25.3), (.7, 10.4, 9.3, 32.7), (.93, *wrist), (1, *wrist)], t),
               turns([(0, still), (.2, to((-.2, .9, .2), (0, -.3, .95))), (.35, to((.5, .2, -.8), (.2, .9, .3))), (.5, to((.5, .2, -.8), (.2, .9, .3))),
                      (.7, to((-.2, .9, .2), (0, -.3, .95))), (.93, still), (1, still)], t))
        worn(row, keys([(0, 0), (.2, 3), (.36, -12), (.5, -4), (.65, 3), (1, 0)], t)[0])

    down = drop_forward(p, 8.2, 94)

    def drop(row, t):
        k = down(row, t)
        place = keys([(0, *staff), (.15, -11.2, -7.2, 30.5), (.4, -12.6, 1, 26), (.64, -13.6, 13, 5), (1, -13.6, 13, 5)], t)
        turn = turns([(0, one), (.15, tip(3)), (.4, tip(-45, 0, 4)), (.64, tip(-110, 0, 8)), (1, tip(-110, 0, 8))], t)
        p.hold(row, [20], staff, turn, place, [('r', 0)])
        # The hand he shaded his eyes with goes out to break his fall.
        p.free(row, 'l', keys([(0, *wrist), (.2, 8.9, 6.3, 37.3), (.42, 12, 8.1, 37.8), (.66, 14.7, 4.3, 34.7), (1, 14.7, 4.3, 34.7)], t),
               turns([(0, still), (.42, to((.2, .5, .85), (0, -.85, .5))), (.66, to((.3, .1, .95), (0, -1, .1))), (1, to((.3, .1, .95), (0, -1, .1)))], t))
        worn(row, keys([(0, 0), (.2, 4), (.45, -12), (.6, -6), (.78, 11), (1, 11)], t)[0], k)

    foot_, J, along = STAFF[0][0], pack.J, pack.J['hand_r'] - pack.J['upperarm_r']

    def struck(row, t):
        # The map shoves and leans him back already. His knees take the weight, his left shoulder gives and his arm comes down as a guard.
        # He comes up out of his knees first, and the arm goes back to his brow last.
        k, a = keys([(0, 0), (.13, 1), (.22, .97), (.48, .5), (.72, .1), (.88, 0), (1, 0)], t)[0], keys([(0, 0), (.14, 1), (.4, .95), (.64, .5), (.88, 0), (1, 0)], t)[0]
        p.body(row, k * np.array([.3, -.4, -3.6]), k * np.array([-1, 2, -5]), k * np.array([-3, 8, -26]), k * np.array([-2, -7, 14]))
        p.leg(row, 'l')
        p.leg(row, 'r')
        # He hangs on to the staff, which tips about its foot on the stone. That arm is nearly straight, and its elbow would change sides as
        # his chest turns past it: so the elbow goes with the line from shoulder to hand.
        end, shoulder = about(tip(-4.5 * k, 1.5 * k), foot_, foot_), at(row[B['spine_03']], J['upperarm_r'])
        now = at(end, J['hand_r']) - shoulder
        axis = np.cross(unit(along), unit(now))
        side = turned(axis / max(np.linalg.norm(axis), 1e-9) * np.arctan2(np.linalg.norm(axis), unit(along) @ unit(now)))
        row[20] = p.limb(row, ('upperarm', 'lowerarm', 'hand'), 'r', about(side, J['upperarm_r'], shoulder), end)
        guard = to((-.8, .35, .5), (.1, -1, .05))
        p.free(row, 'l', wrist + (np.array([3.4, 9.6, 31.8]) - wrist) * a, between(still, guard, a), 60 * a)
        worn(row, keys([(0, 0), (.1, 1.5), (.35, -9), (.64, 2.5), (.9, 0), (1, 0)], t)[0])

    p.clip('march', 48, .9, go, True, stride=35.94)
    p.clip('strike', 64, 1.1, blow, hit=.35)
    p.clip('fall', 44, .7, drop)
    p.clip('hit', 24, .62, struck)
    p.write(pack)


def scout_staff(pack):
    """In the blow the staff comes down past his right side: its rear end stays outside the cloak, and the fork lands where he looks. This comes
    after `tuck`, which fits the two coarser copies to rows of the blow: made any earlier, it would move their corners all over."""
    p, (staff, J), one = Poser(pack, SCOUT_HANDS), (STAFF[0][4], pack.J), np.eye(3)
    clip = pack.list['clips']['strike']
    aside = lambda *v: tip(0, 0, -23) @ tip(*v)  # noqa: E731
    for i, row in enumerate(pack.poses[clip['first']:][:clip['count']]):
        t = i / (clip['count'] - 1)
        place = keys([(0, *staff), (.1, -11, -7.5, 30.5), (.21, -10.5, -6, 38.5), (.29, -10.5, 2.5, 38), (.35, -8.8, 9.6, 32), (.45, -8.4, 9, 27.8),
                      (.6, -9.4, 6.5, 27.8), (.8, -10.8, -4.6, 29.5), (.93, *staff), (1, *staff)], t)
        turn = turns([(0, one), (.1, tip(4, 4)), (.21, tip(24, 12)), (.35, aside(-92, 6, 4)), (.45, aside(-110, 4, 6)), (.6, aside(-80, 6)), (.9, one), (1, one)], t)
        p.hold(row, [20], staff, turn, place, [('r', 0)])
        # Left to itself the elbow would turn over as his hand passes his shoulder. It points out to his right, then down.
        shoulder, bent, hand = (at(row[B[on]], J[b]) for on, b in (('spine_03', 'upperarm_r'), ('upperarm_r', 'lowerarm_r'), ('hand_r', 'hand_r')))
        axis, k = unit(hand - shoulder), keys([(0, 0), (.1, 0), (.22, 1), (.72, 1), (.9, 0), (1, 0)], t)[0]
        off = bent - shoulder - (bent - shoulder) @ axis * axis
        way = keys([(0, -6, 0, 2), (.22, -6, -1, 1.5), (.35, -5, -3, 1), (.6, -5, -4, -1), (.72, -5, -4, -2.5), (1, -5, -3, -3)], t)
        way = (1 - k) * unit(off) + k * unit(way - way @ axis * axis)
        p.hold(row, [20], staff, turn, place, [('r', np.degrees(np.arctan2(np.cross(off, way) @ axis, off @ way)))])


def scout_cloak(pack):
    """Fold the cloak over the fallen Scout after fitting the three meshes to one another."""
    cloak, hem = 19, 21
    # The belt bags already travel with the pelvis. Give their bone to the hem.
    assert np.array_equal(pack.poses[:, hem], pack.poses[:, B['pelvis']])
    bones = pack.skin[:, :4]
    bones[bones == hem] = B['pelvis']
    pack.poses[:, hem] = pack.poses[:, cloak]

    # Split only the cloak's share, keeping the shoulders attached and the lining with the cloth.
    _, y, z = pack.v['p'].T
    tail = step(z, 29, 19) * step(-y, 3, 11)
    # The coarsest mesh spans the back with long triangles. Support the hem from above
    # and carry the fold up to the collar so the tunic stays underneath.
    far = pack.corners(2)
    back = -y[far]
    tail[far] = tail[far] * (1 - .25 * step(back, 5, 10)) + .7 * (1 - tail[far]) * step(back, 1.4, 3.4)
    for i in np.flatnonzero(bones[:, 0] == cloak):
        weights = pack.skin[i, 4:]
        share = round(tail[i] * weights[0])
        if share == weights[0]:
            bones[i, 0] = hem
        elif share:
            free = np.flatnonzero(weights == 0)[0]
            weights[0] -= share
            bones[i, free], weights[free] = hem, share
            order = np.argsort(-weights.astype(int), kind='stable')
            pack.skin[i] = np.r_[bones[i, order], weights[order]]

    # The free arm now hangs beside the body. Sweep the left edge and its
    # lining behind the elbow, easing back to the pinned collar and the hem.
    cloth = (np.isin(pack.skin[:, :4], [cloak, hem]) & (pack.skin[:, 4:] > 0)).any(1)

    # Include the last row sewn to the collar. It follows the chest alone.
    # On the far mesh one long face spans this row and the elbow.
    for level in pack.levels:
        offset, _ = level['corners']
        first, count = level['indices']
        faces = pack.i[first:first + count].reshape(-1, 3) + offset
        cloth[faces[cloth[faces].any(1)]] = True

    def drape(points):
        x, y, z = points.T
        # Gather the fold in towards the neck. At the pin the cloth still
        # rests on the sleeve. Only below it does the free edge turn back.
        tuck = 2.2 * step(x, 0, 6) * step(z, 26, 32) * step(z, 35, 33)
        back = 6.8 * step(x, 1, 6) * step(y, -10, 4) * step(z, 16, 23) * step(z, 33.4, 28)
        return np.stack((x - tuck, y - back, z), axis=1)

    p = pack.v['p'][cloth].astype(float)
    n = pack.v['n'][cloth].astype(float)
    # Carry the normals through the bend, including the lining. Sample on
    # either side of the fold to soften the turn over the shoulder.
    jacobian = np.stack([drape(p + d) - drape(p - d) for d in np.eye(3) * .45], 1)
    n = np.linalg.solve(jacobian, n[..., None])[..., 0]
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    # Leave a little more thickness where the outer fold crosses its lining.
    x, y, z = p.T
    loft = .14 * step(x, 5, 8) * step(y, -16, -7) * step(z, 29, 25) * step(z, 12, 17)
    loft[np.flatnonzero(cloth) >= far.start] = 0  # The far copy has no lining.
    pack.v['p'][cloth] = drape(p) + loft[:, None] * n
    pack.v['n'][cloth] = np.rint(127 * n)

    # The detailed tunic ends at the old cloak edge. Carry its cut edge
    # round the left flank from collar to belt, keeping UV duplicates sewn.
    tunic = pack.v['p'][16:339]
    for corner, point in (
        (34, (2.55, -3.35, 32.5)), (18, (4.15, -1.45, 32.4)),
        (25, (3.15, -3.15, 28.4)), (206, (3.2, -3.12, 28.6)),
        (200, (3.4, -2.3, 25.15)), (196, (2.83, -1.98, 24.3)),
    ):
        tunic[(tunic == pack.v['p'][corner]).all(1)] = point
    # The skirt overlaps the shirt even when he bends at the waist.
    x, y, z = pack.v['p'][651:974].T
    z[(z > 24.5) & (x > -.5) & (y < 1.)] += 1.6

    collar, fold = np.array([.72, 1.13, 33.94]), np.array([2., -5.7, 26.])
    rows = pack.rows('fall')
    for i, row in enumerate(rows):
        t = i / (len(rows) - 1)
        # First the collar dips, then the hem swings in and settles on the back.
        swing = -4 * step(t, .18, .68)
        dip = 4 * step(t, 0, .13) + swing
        bend = 14 * step(t, 0, .14) + 37 * step(t, .21, .60)
        # Start from the packed pose so the fold reproduces the tested animation byte for byte.
        upper = row[cloak].astype('<f4').astype(float)
        turn = turned(np.radians([dip, .55 * swing, 0])) @ upper[:, :3]
        row[cloak] = about(turn, collar, at(upper, collar))
        row[hem] = about(turn @ turned(np.radians([bend, swing, 0])), fold, at(row[cloak], fold))
        # Leave room for the tunic and the bags under the folds.
        row[[cloak, hem], 2, 3] += np.array([.66, 2.88]) * step(t, .42, .68)


def shoulders(fig, part, J, wide):
    """An old coat's shoulders go in under the new sleeves."""
    middle = (J['upperarm_l'] + J['upperarm_r'])[0] / 2
    for k, (body, *_) in enumerate(fig.levels):
        c = np.unique(body.f[fig.part[k] == part])
        p = body.v['p'][c]
        x, high = p[:, 0] - middle, step(p[:, 2], 26.5, 29.5)
        past = np.maximum(np.abs(x) - wide, 0)
        p[:, 0] -= np.sign(x) * past * .85 * high
        p[:, 2] -= .35 * past * step(p[:, 2], 31, 33)
        body.v['p'][c] = p


def take(pack, hands, out):
    """The standing figure's arms go to new hands. `out` says which way each elbow points."""
    for s, hand in hands.items():
        pack.J[f'lowerarm_{s}'] = elbow(pack.J, s, hand.wrist, out[s])
        pack.J[f'hand_{s}'] = hand.wrist


# The M1 rifle: 43 1/2 inches, 23.8 units. The stock ends behind the gas cylinder, and the bayonet's blade is 10 inches.
GARAND = np.array([7.5, 1.0, 2.8]), np.array([.03, .045, 1.]), np.array([-.35, -1., 0])
GRIP = Along(None, *GARAND, 19).at(19.3, -.15)
INFANTRY_HANDS = {
    'l': Hand(True, GRIP, (-.35, .92, .05), GARAND[1], .44, 1.),
    'r': Hand(False, (-9.0, .3, 38.2), (.05, .25, 1.), (.85, .1, .3), .72, 1.),
}
SERVICE = [rgb(38, 24, 17), rgb(88, 57, 38), rgb(150, 108, 76)]
OLIVE = [rgb(40, 43, 28), rgb(110, 114, 78), rgb(176, 176, 132)]
DRAB = [rgb(38, 39, 27), rgb(98, 98, 68), rgb(158, 154, 114)]
WEB = [rgb(84, 68, 40), rgb(186, 164, 114), rgb(236, 218, 170)]


def boot(tone):
    """A laced boot: a cap over its toes, a seam and rows of laces on the instep."""
    def rule(u, v):
        m = np.abs(u - .5)
        lace = (np.abs(np.sin(v * 52)) < .4) & (m < .10) & (v > .30) & (v < .68)
        out = .05 + .28 * grain(u, v, 5, 8, 6) + .45 * step(m, .42, .1) - .7 * (np.abs(v - .80) < .012) - .8 * step(m, .38, .5) - .5 * (np.abs(m - .115) < .012) * ((v > .28) & (v < .7))
        return np.where(lace, .9, out)
    return flat(tone)(rule)


def wood(u, v):
    return flat(WOOD)(lambda u, v: .05 + .35 * grain(u, v, 9, 7, 4) + .22 * grain(u, v, 26, 9, 8))(u, v)


def steel(u, v):
    return flat(STEEL)(lambda u, v: -.25 + .25 * np.cos(TAU * u) + .22 * grain(u, v, 4, 9, 3))(u, v)


def garand(fig, level, wood_, steel_, web_):
    gun = Along(fig, *GARAND, 19)
    n = [10, 6, 4][level]
    few = lambda rows: rows if level == 0 else rows[::2] if level == 1 and len(rows) > 3 else [rows[0], rows[-1]]  # noqa: E731
    stock = [(0, -1.45, 1.22, .40), (.4, -1.45, 1.26, .46), (3.4, -1.2, 1.0, .46), (6., -.84, .56, .38), (7.4, -.62, .54, .40), (8.5, -.5, .74, .54), (13.4, -.42, .68, .56), (17.6, -.24, .54, .48), (19.6, -.14, .44, .42)]
    if level:
        stock = [stock[k] for k in ((0, 2, 3, 5, 6, 8) if level == 1 else (0, 3, 8))]
    gun.bar(level, stock, n, wood_, 2.6)
    if level < 2:
        gun.bar(level, few([(8.3, .18, .34, .40), (8.6, .24, .46, .44), (12.4, .24, .44, .44), (12.9, .16, .3, .36)]), [6, 4][level], steel_, 3)
        gun.bar(level, few([(12.9, .18, .34, .40), (19.5, .12, .28, .32)]), [6, 4][level], wood_, 2.4)
    gun.bar(level, [(19.3, .08, .20, .20), (23.8, .08, .17, .17)], [7, 4, 3][level], steel_)
    if level < 2:
        gun.bar(level, [(19.4, -.36, .20, .20), (22.0, -.36, .20, .20)], [6, 3][level], steel_)
    if not level:
        gun.bar(0, [(21.5, .42, .34, .07), (22.1, .42, .26, .07)], 4, steel_)
        gun.bar(0, [(8.7, .74, .22, .16), (9.3, .74, .22, .16)], 4, steel_)
        gun.bar(0, [(12.2, .1, .13, .72), (12.5, .1, .13, .72)], 4, steel_)
        guard = gun.at([7.3, 7.6, 8.6, 9.2], [-1.05, -1.6, -1.65, -1.15])
        fig.tube(0, curve(guard, 6), .14, .07, gun.left, 4, steel_, 19)
    # The bayonet under the muzzle, and a canvas sling drawn tight.
    gun.bar(level, [(21.9, -.62, .24, .18), (24.2, -.62, .26, .18)], [6, 4, 3][level], wood_, 3)
    if not level:
        gun.bar(0, [(24.15, -.30, .52, .10), (24.35, -.30, .52, .10)], 4, steel_)
    gun.bar(level, few([(24.3, -.60, .27, .07), (28.4, -.60, .24, .06), (29.6, -.50, .03, .02)]), 4, steel_)
    if level < 2:
        fig.tube(level, curve(gun.at([1.6, 2.6, 9., 15.6, 16.4], [-2.35, -2.6, -1.75, -1.15, -.75]), [7, 4][level]), .27, .06, gun.left, 4, web_, 19)


def remake_infantry(pack, J):
    fig = Figure(pack)
    fig.drop([1, 2, 3, 4, 6, 9, 10, 11, 20, 23, 25, 31, 32, *range(27, 31), 33, 34], far=[17, 14, 22])
    fig.thin(0, {7: 860, 13: 300, 8: 300, 19: 460})
    fig.thin(1, {7: 360, 13: 120, 8: 130, 19: 200, 16: 130})
    fig.thin(2, {7: 110, 13: 40, 8: 44, 19: 60, 16: 50})
    shoulders(fig, 7, J, 4.3)
    fig.settle()
    sleeve_ = fig.patch('sleeve', 110, 150, flat(OLIVE)(lambda u, v: .02 + .55 * crease(np.sin(TAU * v * 4.5 + 1.9 * np.cos(TAU * u + 1) + 4.5 * grain(u, v, 5, 3, 3)), .3) * (.35 + .65 * np.exp(-((v - .5) / .2) ** 2) + .3 * step(v, .7, 1))
                                                         + .1 * grain(u, v, 12, 12, 5) - .9 * (np.abs(v - .93) < .008)))
    leg_ = fig.patch('leg', 120, 150, flat(DRAB)(lambda u, v: .0 + .5 * crease(np.sin(TAU * v * 3.5 + 1.7 * np.cos(TAU * u) + 4.5 * grain(u, v, 5, 3, 7)), .3) * (.3 + .7 * step(v, .4, .7)) + .1 * grain(u, v, 14, 12, 5) - .5 * (np.abs(u - .25) < .008)))

    def legging(u, v):
        out = flat([c * .92 for c in WEB])(lambda u, v: .0 + .14 * grain(u, v, 18, 14, 5) + .3 * crease(np.sin(TAU * v * 2.5 + 2 * grain(u, v, 3, 3, 4)), .3) - .7 * (np.abs(v - .04) < .02) - .8 * (np.abs(u - .06) < .008))(u, v)
        m = np.minimum(u, 1 - u)
        zig = np.abs(((v * 9) % 1) - .5) * 2
        out = mix(out, WEB[0], 1. * (np.abs(np.where(u > .5, u - 1, u) - (.045 * (zig * 2 - 1))) < .010) * (v > .06) * (v < .95))
        return mix(out, rgb(120, 92, 48), 1. * (np.hypot((m - .052) * 9, ((v * 9) % 1 - .5)) < .22))
    legging_ = fig.patch('legging', 100, 84, legging)
    hand_ = fig.patch('hand', 150, 72, hand_paint(SKIN))
    boot_, sole_ = fig.patch('boot', 84, 110, boot(SERVICE)), fig.patch('sole', 90, 12, sole)
    wood_, steel_ = fig.patch('wood', 48, 250, wood), fig.patch('steel', 28, 120, steel)
    web_ = fig.patch('web', 22, 120, flat(WEB)(lambda u, v: .15 + .25 * grain(u, v, 9, 40, 6) - .6 * step(np.abs(np.cos(TAU * u)), .86, .96)))
    shot_ = fig.patch('grenade', 64, 48, flat([rgb(26, 29, 22), rgb(70, 77, 54), rgb(134, 140, 106)])(
        lambda u, v: .35 - 1.2 * (np.minimum(np.abs(np.sin(TAU * u * 4)), np.abs(np.sin(TAU * v * 3.5))) < .3)))
    grab = INFANTRY_HANDS['r']
    for level in range(3):
        for s, hand in INFANTRY_HANDS.items():
            hand.make(fig, level, hand_, HAND[s])
            a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
            limb(fig, level, (a, b, c), (B[f'upperarm_{s}'], B[f'lowerarm_{s}']),
                 [(-.22, 1.1, 1.2), (-.05, 1.55, 1.65), (.2, 1.62, 1.75), (.6, 1.42, 1.5), (1., 1.32, 1.36), (1.5, 1.12, 1.14), (1.88, .84, .84), (1.93, .86, .86), (1.94, .56, .56)], [12, 7, 4][level],
                 [11, 7, 4][level], sleeve_, Z if s == 'l' else X, above=4, below=HAND[s], folds=lambda t, a: .12 * np.sin(8 * t + 2 * np.sin(a)) * step(t, .3, .7))
            side = X if s == 'l' else -X
            a, b, c = (J[f'{n}_{s}'] for n in ('thigh', 'calf', 'foot'))
            limb(fig, level, (a, b, c), (B[f'thigh_{s}'], B[f'calf_{s}']),
                 [(.0, 2.1, 2.4), (.3, 2.25, 2.45), (.7, 2.0, 2.15), (1., 1.82, 1.95), (1.2, 1.74, 1.85), (1.36, 1.78, 1.9), (1.46, 1.5, 1.6), (1.47, 1.1, 1.2)], [10, 7, 4][level],
                 [12, 8, 5][level], leg_, side, above=B['pelvis'], folds=lambda t, a: .13 * np.sin(9 * t + 1.7 * np.sin(a)) * step(t, .5, .9))
            limb(fig, level, (a, b, c), (B[f'thigh_{s}'], B[f'calf_{s}']), [(1.36, 1.3, 1.42), (1.55, 1.26, 1.42), (1.8, 1.05, 1.16), (1.98, 1.02, 1.14), (2.17, 1.16, 1.4)], [6, 3, 2][level],
                 [12, 7, 4][level], legging_, side, below=B[f'foot_{s}'])
            foot(fig, level, c, {'l': (.55, .85), 'r': (-.3, 1)}[s], boot_, sole_, B[f'foot_{s}'], size=1.12)
        garand(fig, level, wood_, steel_, web_)
        # A grenade: a squared iron body, its fuse and the lever down its side.
        up = grab.up
        many = [8, 5, 3][level]
        t = np.linspace(-1, 1, many)
        fig.tube(level, grab.grip + np.outer(t * 1.22, up), .80 * np.sqrt(np.maximum(1 - (t * .93) ** 2, 0)), .80 * np.sqrt(np.maximum(1 - (t * .93) ** 2, 0)), grab.ahead, [10, 7, 4][level], shot_, 20, caps=True)
        if level < 2:
            fig.tube(level, grab.grip + np.outer([1.15, 1.75], up), .30, .30, grab.ahead, [6, 4][level], steel_, 20)
        if not level:
            lever = grab.grip + np.outer([1.78, 1.7, .9, -.3], up) + np.outer([-.2, .5, .98, 1.02], unit(grab.ahead + .5 * grab.back))
            fig.tube(0, curve(lever, 6), .07, .2, grab.ahead, 4, steel_, 20)
        if level < 2:  # The braces, from the belt over his shoulders to the pack.
            for way in (1, -1):
                front = fig.over(7, [[.15 + way * x, 0, z] for x, z in ((1.75, 25.2), (1.85, 26.6), (2.0, 28.2), (2.2, 29.8), (2.4, 31.4), (2.55, 32.8), (2.6, 33.8))], .2)
                back = fig.over(7, [[.15 + way * x, 0, z] for x, z in ((2.6, 33.6), (2.5, 32.4))], ahead=-1)
                top = [front[-1] * (1 - k) + back[0] * k + Z * 1.15 for k in (.3, .7)]
                line = curve([*front, *top, *back], [14, 7][level])
                fig.like(fig.tube(level, line, .40, .07, X, 4, web_, 4, caps=None), 7, level)
    fig.finish()
    fig.light(['sleeve', 'leg', 'legging', 'boot'], .2)
    print(pack.unit, fig.counts(), f'{fig.used.mean():.0%} of the sheet')


def infantry_clips(pack):
    p, one = Poser(pack, INFANTRY_HANDS), np.eye(3)
    gun, shot = GRIP, INFANTRY_HANDS['r'].grip
    walk = march(p, up=2.4, ahead=(3.2, 4.4), lean=-6, twist=6)

    def go(row, t):
        side = walk(row, t)
        p.hold(row, [19], gun, tip(-38 + 2 * side), gun + [.5, 1.2 - 1.6 * side, 1.4], [('l', 0)])
        p.hold(row, [20], shot, tip(-34, 0, 0), [-7.4, 4.8 + 1.2 * side, 31.0], [('r', 48)])

    def blow(row, t):
        # He leans back over his right leg, steps in with his left, throws over his shoulder and follows it through. Then he takes another from his belt.
        p.body(row, keys([(0, 0, 0, 0), (.2, -.7, -1.9, -.9), (.35, .5, 2.3, -.9), (.47, .6, 3.0, -1.5), (.72, .3, 1.2, -.7), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, 5, 0, 12), (.35, -7, 0, -10), (.47, -11, 0, -16), (.72, -3, 0, -4), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, 13, 0, 24), (.35, -10, 0, -22), (.47, -26, 0, -34), (.72, -10, 0, -6), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, -8, 0, -34), (.35, 8, 0, 28), (.47, 22, 0, 40), (.72, -6, 0, 8), (.85, 0, 0, 2), (1, 0, 0, 0)], t))
        k = keys([(0, 0, 0), (.08, 0, 0), (.2, 1.4, 3.2), (.33, 4., 0), (.66, 4., 0), (.8, 1.8, 1.2), (.92, 0, 0), (1, 0, 0)], t)
        p.leg(row, 'l', (0, k[0], k[1]), (7 * k[1], 0, 0))
        k = keys([(0, 0), (.27, 0), (.38, 1), (.5, 1), (.72, 0), (1, 0)], t)[0]
        p.leg(row, 'r', (0, .8 * k, 1.5 * k), (-32 * k, 0, 0))
        p.hold(row, [19], gun, turns([(0, one), (.2, tip(-34)), (.35, tip(-52, 6)), (.5, tip(-40, 6)), (.9, one), (1, one)], t),
               keys([(0, *gun), (.2, 7.4, 6.2, 25.6), (.35, 9.4, 1.4, 24.6), (.5, 9.2, -.2, 24.2), (.72, 8.6, 1.8, 24.4), (.9, *gun), (1, *gun)], t), [('l', 0)])
        hand = keys([(0, *shot), (.2, -8.4, -7.6, 36.), (.28, -7., -3.4, 41.6), (.35, -4.2, 5.2, 42.6), (.42, -1.2, 9.6, 36.), (.5, .4, 8.6, 29.), (.68, -3.6, 5.4, 26.4), (.74, -3.8, 5.8, 26.8), (.93, *shot), (1, *shot)], t)
        turn = turns([(0, one), (.2, tip(42)), (.28, tip(18)), (.35, tip(-34)), (.5, tip(-104)), (.7, tip(-100)), (.93, one), (1, one)], t)
        m = p.hold(row, [20], shot, turn, hand, [('r', 0)])
        if .35 < t < .7:
            # It flies as far as the next hex, and lies out of sight under the stone until he takes the next.
            k = (t - .35) / .24
            place = at(blow.last, shot) + [2.5 * k, 74 * k, 14 * k - 53 * k * k] if k < 1 else np.array([0, 0, -19.])
            row[20] = about(tip(-34 - 500 * k), shot, place)
        elif t <= .35:
            blow.last = m

    down = fall(p, 7.2, lie=86)

    def drop(row, t):
        k = down(row, t)
        p.hold(row, [19], gun, turns([(0, one), (.2, tip(-4)), (.66, tip(74, 12, -14)), (1, tip(74, 12, -14))], t),
               keys([(0, *gun), (.2, 9., 2, 23.6), (.4, 11.8, -4, 19), (.66, 13.6, -9.5, 6), (1, 13.6, -9.5, 5.8)], t), [('l', 0)])
        p.free(row, 'r', keys([(0, *pack.J['hand_r']), (.2, -10., 2.5, 35.5), (.45, -12.6, 2.5, 34), (.72, -13.4, -2.6, 33.2), (1, -13.4, -2.8, 32.8)], t),
               turns([(0, one), (.45, tip(-10, -40)), (.72, tip(20, -78)), (1, tip(20, -78))], t))
        row[20] = row[HAND['r']]

    p.clip('march', 48, .8, go, True, stride=23.905)
    p.clip('strike', 78, 1.3, blow, hit=.35)
    p.clip('fall', 44, .7, drop)
    p.write(pack)


# The Lebel rifle: 1.30 metres, 28 units, and a bayonet with 52 centimetres of thin cross-shaped blade.
LEBEL = np.array([-7.7, 2.9, 2.8]), np.array([-.035, .0, 1.]), np.array([.3, -1., 0])
TRENCH_HANDS = {
    'r': Hand(False, Along(None, *LEBEL, 19).at(23.4, -.12), (.3, .95, .05), LEBEL[1], .44, 1.),
    'l': Hand(True, (3.6, 3.75, 29.5), (-1, .16, .12), (.03, -.22, 1), .26, 1.),
}
BLUE = [rgb(50, 56, 70), rgb(126, 136, 152), rgb(192, 201, 212)]


def lebel(fig, level, wood_, steel_):
    gun = Along(fig, *LEBEL, 19)
    n = [10, 6, 4][level]
    stock = [(0, -1.5, 1.2, .40), (.4, -1.5, 1.24, .46), (4., -1.15, .92, .46), (7., -.72, .52, .38), (8.4, -.52, .54, .42), (9.6, -.55, .74, .50), (13.8, -.5, .66, .52), (14.4, -.28, .54, .48), (20., -.2, .46, .42), (25.2, -.12, .38, .36)]
    if level:
        stock = [stock[k] for k in ((0, 2, 3, 5, 7, 9) if level == 1 else (0, 3, 9))]
    gun.bar(level, stock, n, wood_, 2.6)
    if level < 2:
        gun.bar(level, [(9., -.2, .5, .46), (9.3, -.2, .62, .56), (13.9, -.2, .62, .56), (14.2, -.2, .5, .5)] if not level else [(9., -.2, .62, .56), (14.2, -.2, .62, .56)], [8, 4][level], steel_, 3.4)
    gun.bar(level, [(25., .02, .21, .21), (28, .02, .19, .19)], [7, 4, 3][level], steel_)
    if not level:
        for s, high in ((18.2, .50), (24.6, .42)):
            gun.bar(0, [(s, -.17, high, high * .94), (s + .5, -.17, high, high * .94)], 8, steel_, 2.6)
        gun.bar(0, [(15., .42, .16, .22), (17., .42, .16, .22)], 4, steel_)
        gun.bar(0, [(27.3, .34, .2, .06), (27.7, .34, .2, .06)], 4, steel_)
        fig.tube(0, curve(gun.at([8.2, 8.5, 9.8, 10.3], [-1.0, -1.65, -1.75, -1.25]), 6), .14, .07, gun.left, 4, steel_, 19)
        fig.tube(0, gun.at([9.9, 9.9, 9.7], [.1, -.15, -.35], [-.5, -1.1, -1.5]), [.12, .12, .24], [.12, .12, .24], gun.way, 5, steel_, 19, caps=True)
    gun.bar(level, [(25.7, -.62, .26, .2), (28.2, -.58, .28, .22)], [6, 4, 3][level], steel_, 3)
    if not level:
        gun.bar(0, [(28.1, -.25, .62, .12), (28.35, -.25, .62, .12)], 4, steel_)
    gun.bar(level, [(28.3, -.55, .19, .19), (36.5, -.55, .15, .15), (39.4, -.55, .02, .02)], [4, 4, 3][level], steel_)


def remake_trench(pack, J):
    fig = Figure(pack)
    small = [k for k in np.unique(fig.part[0]).tolist() if (fig.part[0] == k).sum() < 22]
    fig.drop([1, 2, 3, 4, 14, 16, 25, 30, 31, 33, 35, *small], far=[13, 32])
    fig.thin(0, {12: 1150, 11: 470, 21: 330, 24: 460, 18: 330})
    fig.thin(1, {12: 390, 11: 190, 21: 120, 24: 200, 18: 150})
    fig.thin(2, {12: 110, 11: 76, 21: 40, 24: 60, 18: 60, 23: 8, 34: 12})
    shoulders(fig, 12, J, 4.2)
    for k, (body, *_) in enumerate(fig.levels):  # His flask hung in the air beside him.
        body.v['p'][np.unique(body.f[fig.part[k] == 34])] += [-.75, .1, .2]
    fig.settle(False)
    wood_, steel_ = fig.patch('wood', 48, 250, wood), fig.patch('steel', 28, 160, steel)
    blue = flat(BLUE)
    sleeve_ = fig.patch('sleeve', 110, 150, blue(lambda u, v: .05 + .55 * crease(np.sin(TAU * v * 4.5 + 1.9 * np.cos(TAU * u + 1) + 4.5 * grain(u, v, 5, 3, 3)), .3) * (.35 + .65 * np.exp(-((v - .5) / .2) ** 2) + .3 * step(v, .7, 1))
                                                 + .1 * grain(u, v, 12, 12, 5) - .9 * (np.abs(v - .84) < .008) - .5 * (v > .965)))
    leg_ = fig.patch('leg', 70, 50, blue(lambda u, v: -.45 + .3 * grain(u, v, 6, 4, 5)))

    def wrap(u, v):
        """Bands of cloth wound up from the boot, each over the last."""
        k = (v * 9 + u + .12 * grain(u, v, 6, 9, 4)) % 1
        out = flat([rgb(56, 58, 64), rgb(124, 130, 138), rgb(184, 190, 196)])(lambda u, v: .35 - 1.35 * step(k, .80, .97) + .25 * step(k, .2, 0) + .16 * grain(u, v, 14, 14, 5))(u, v)
        return mix(out, rgb(122, 98, 72), .45 * step(v, .45, 1) * step(grain(u, v, 7, 5, 9), -.4, .5))
    wrap_ = fig.patch('puttee', 100, 100, wrap)
    hand_ = fig.patch('hand', 150, 72, hand_paint(SKIN))
    boot_, sole_ = fig.patch('boot', 84, 110, boot([rgb(30, 21, 16), rgb(76, 51, 36), rgb(136, 100, 74)])), fig.patch('sole', 90, 12, sole)
    strap_ = fig.patch('strap', 20, 120, flat(LEATHER)(lambda u, v: .15 + .35 * grain(u, v, 3, 16, 6) - .6 * step(np.abs(np.cos(TAU * u)), .82, .95)))
    grab = TRENCH_HANDS['l']
    for level in range(3):
        for s, hand in TRENCH_HANDS.items():
            hand.make(fig, level, hand_, HAND[s])
            a, b, c = (J[f'{n}_{s}'] for n in ('upperarm', 'lowerarm', 'hand'))
            limb(fig, level, (a, b, c), (B[f'upperarm_{s}'], B[f'lowerarm_{s}']),
                 [(-.22, 1.1, 1.2), (-.05, 1.6, 1.7), (.2, 1.7, 1.82), (.6, 1.52, 1.6), (1., 1.42, 1.48), (1.5, 1.3, 1.34), (1.86, 1.16, 1.16), (1.9, 1.2, 1.2), (1.91, .6, .6)], [12, 7, 4][level],
                 [11, 7, 4][level], sleeve_, Z, above=4, below=HAND[s], folds=lambda t, a: .12 * np.sin(8 * t + 2 * np.sin(a)) * step(t, .3, .7))
            side = X if s == 'l' else -X
            a, b, c = (J[f'{n}_{s}'] for n in ('thigh', 'calf', 'foot'))
            legs = (B[f'thigh_{s}'], B[f'calf_{s}'])
            limb(fig, level, (a, b, c), legs, [(.35, 1.9, 2.1), (.8, 1.75, 1.95), (1.05, 1.55, 1.7)], [4, 3, 2][level], [10, 6, 4][level], leg_, side)
            limb(fig, level, (a, b, c), legs, [(.93, 1.6, 1.7), (.96, 1.85, 2.0), (1.15, 1.75, 1.95), (1.4, 1.8, 2.05), (1.7, 1.42, 1.55), (1.98, 1.14, 1.24), (2.17, 1.16, 1.4)], [9, 5, 3][level],
                 [13, 8, 5][level], wrap_, side, below=B[f'foot_{s}'])
            foot(fig, level, c, {'l': (.42, .9), 'r': (-.25, 1)}[s], boot_, sole_, B[f'foot_{s}'], size=1.12)
        lebel(fig, level, wood_, steel_)
        if level < 2:  # Two leather straps from the belt over his shoulders to the pack. He holds the left one a little off his chest.
            for way in (1, -1):
                x = [3.3, 3.45, 3.5, 3.55, 3.5, 3.4] if way > 0 else [-1.75, -1.85, -1.9, -1.9, -1.9, -1.85]
                front = fig.over(12, [[a, 0, z] for a, z in zip(x, (25.3, 27.2, 29.2, 31., 32.6, 34.))], .2)
                if way > 0:
                    front = np.array([front[0], front[1] + [0, .35, 0], grab.grip - grab.up * 1.0, grab.grip + grab.up * 1.0, front[4] + [0, .25, 0], front[5]])
                rear = np.array([[x[-1], -3.6, 34.9], [x[-1], -4.6, 33.4]])
                top = [front[-1] * (1 - k) + rear[0] * k + Z * h for k, h in ((.3, 1.1), (.75, .9))]
                fig.like(fig.tube(level, curve([*front, *top, *rear], [15, 8][level]), .42, .09, X, 4, strap_, 4, caps=None), 12, level)
            # The flask's strap crosses his chest from the other shoulder.
            line = fig.over(12, [[a, 0, z] for a, z in ((-1.9, 33.6), (-1.5, 32.3), (-.4, 30.7), (1., 29.), (2.4, 27.3), (3.9, 25.7), (4.9, 24.9))], .22)
            line = np.array([*line, [6.1, -.9, 24.2], [6.1, -2.4, 23.6]])
            fig.like(fig.tube(level, curve(line, [13, 6][level]), .2, .07, (.75, 0, .65), 4, strap_, 4, caps=None), 12, level)
    fig.finish()
    fig.light(['sleeve', 'puttee', 'boot'], .2)
    print(pack.unit, fig.counts(), f'{fig.used.mean():.0%} of the sheet')


def trench_clips(pack):
    p, one = Poser(pack, TRENCH_HANDS), np.eye(3)
    gun = Along(None, *LEBEL, 19)
    right, left = TRENCH_HANDS['r'], TRENCH_HANDS['l']
    grip = right.grip
    slide = lambda d: np.c_[np.eye(3), gun.way * d]  # noqa: E731
    walk = march(p, up=2.4, ahead=(3.4, 4.2), lean=-6, twist=5)
    # The left hand under the stock, its thumb to the muzzle.
    turned_in = basis(gun.left * -.35 + gun.up * .7, gun.way) @ basis(left.ahead, left.up).T
    arm = sum(np.linalg.norm(pack.J[a] - pack.J[b]) for a, b in (('upperarm_l', 'lowerarm_l'), ('lowerarm_l', 'hand_l')))

    def grasp(row, m, k, bend=0.):
        """The left hand from the pack's strap to the rifle: as far along its stock as his arm reaches. On the way it swings out to his left."""
        a = row[B['spine_03']]
        for far in np.arange(13.6, 11., -.05):
            b = join(m, about(turned_in, left.grip, gun.at(far, -.32)))
            if np.linalg.norm(at(b, pack.J['hand_l']) - at(a, pack.J['upperarm_l'])) < .99 * arm:
                break
        turn = between(a[:, :3], b[:, :3], float(k))
        place = at(a, left.grip) * (1 - k) + at(b, left.grip) * k + np.sin(np.pi * k) * np.array([2.2, 1.2, -.6])
        p.arm(row, 'l', about(turn, left.grip, place), bend)

    def go(row, t):
        side = walk(row, t)
        p.hold(row, [19, 20], grip, tip(-17 + 1.5 * side), grip + gun.way * 7 + [-.5, 1.3 * side - .5, -.8], [('r', 0, slide(-7))])
        p.arm(row, 'l', row[B['spine_03']])

    def blow(row, t):
        # On guard with his left side forward, then a long step behind the point. He draws it back and stands.
        p.body(row, keys([(0, 0, 0, 0), (.2, -.4, -1.8, -1.5), (.35, .5, 3.8, -2.3), (.45, .5, 4., -2.4), (.64, -.1, -.4, -1.3), (.9, 0, 0, 0), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, -2, 0, 16), (.35, -9, 0, 20), (.45, -10, 0, 19), (.64, -3, 0, 14), (.9, 0, 0, 0), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, -8, 0, 26), (.35, -15, 0, 20), (.45, -16, 0, 18), (.64, -8, 0, 18), (.9, 0, 0, 0), (1, 0, 0, 0)], t),
               keys([(0, 0, 0, 0), (.2, 6, 0, -36), (.35, 14, 0, -40), (.45, 15, 0, -37), (.64, 6, 0, -26), (.9, 0, 0, 0), (1, 0, 0, 0)], t))
        k = keys([(0, 0, 0), (.06, 0, 0), (.14, .8, 1.), (.2, 1.4, 0), (.27, 3.4, 1.7), (.34, 5.6, 0), (.5, 5.6, 0), (.58, 3.2, 1.4), (.66, 1.4, 0), (.76, 1.4, 0), (.84, .6, .8), (.92, 0, 0), (1, 0, 0)], t)
        p.leg(row, 'l', (0, k[0], k[1]), (6 * k[1], 0, 0))
        k = keys([(0, 0), (.24, 0), (.36, 1), (.48, 1), (.62, 0), (1, 0)], t)[0]
        p.leg(row, 'r', (0, .5 * k, 1.5 * k), (-30 * k, 0, 0))
        d = keys([(0, 0), (.04, 0), (.17, -15.6), (.72, -15.6), (.92, 0), (1, 0)], t)[0]
        spot = gun.way * -15.6 + grip  # The small of the stock.
        place = keys([(0, *spot), (.09, -7.4, 1.2, 13.5), (.2, -4.4, -.9, 25.4), (.35, -2.4, 5.1, 29.2), (.45, -2.4, 5.5, 29.2), (.62, -4.4, -.5, 25.6), (.7, -4.6, -2.2, 24.4), (.8, -7., .4, 16.5), (.92, *spot), (1, *spot)], t)
        turn = turns([(0, one), (.2, tip(-76, 0, -4)), (.35, tip(-84, 0, -6)), (.45, tip(-83, 0, -6)), (.62, tip(-76, 0, -4)), (.7, tip(-70, 0, -4)), (.92, one), (1, one)], t)
        # His left shoulder leads, and both elbows swing clear of his ribs.
        out = keys([(0, 0), (.06, 0), (.2, 1), (.62, 1), (.8, 0), (1, 0)], t)[0]
        m = p.hold(row, [19, 20], spot, turn, place, [('r', 41 * out, slide(d))])
        k = keys([(0, 0), (.06, 0), (.2, 1), (.62, 1), (.76, 0), (1, 0)], t)[0]
        grasp(row, m, k, -67 * k)

    down = fall(p, 8.2, lie=88, feet=5)

    def drop(row, t):
        k = down(row, t)
        p.hold(row, [19, 20], grip, turns([(0, one), (.15, tip(3)), (.66, tip(76, -12, 12)), (1, tip(76, -12, 12))], t),
               keys([(0, *grip), (.2, -9.6, 2, 26), (.42, -12, -5, 18.8), (.66, -13.4, -11, 5.4), (1, -13.4, -11, 5.2)], t), [('r', 0)])
        wrist = pack.J['hand_l']
        p.free(row, 'l', keys([(0, *wrist), (.2, 7.2, 5.6, 31), (.45, 11.4, 3.6, 33.6), (.72, 12.8, -2.6, 33), (1, 12.8, -2.8, 32.4)], t),
               turns([(0, one), (.45, tip(-20, 30, -50)), (.72, tip(-60, 30, -80)), (1, tip(-60, 30, -80))], t))

    p.clip('march', 48, .8, go, True, stride=23.906)
    p.clip('strike', 74, 1.25, blow, hit=.35)
    p.clip('fall', 44, .7, drop)
    p.write(pack)


def build(unit, folder):
    pack = Pack(unit, SOURCE, ROOT)
    UNITS[unit](pack)
    tuck(pack, most=(.8, 1.3 if unit == 'scout' else .7))  # The far cloak has long flat sides.
    if unit == 'scout':
        scout_cloak(pack)
        scout_staff(pack)
    pack.write(folder)
    roll.repair(folder)
    if unit in walk.UNITS:
        walk.write(folder, unit)
    data, listed = idle.made(folder, unit)
    (folder / 'poses.f32').write_bytes(data.tobytes())
    (folder / 'manifest.json').write_text(idle.json.dumps(listed, sort_keys=True) + '\n')
    if unit == 'settler':
        tidy(pack, folder)
    if unit in ('infantry', 'scout'):
        from rests import guns
        guns.from_builder(folder, unit)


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
