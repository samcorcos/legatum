"""Build the Spearman, the Spartan Hoplite, the Phalangite, the Legionary and the Barbarian Spearman of the 3D map.

    python3 tools/art/tabletop/units/spears.py [--out DIR] [unit ...]     write the packs
    python3 tools/art/tabletop/units/spears.py --check                    make them again and compare
    python3 tools/art/tabletop/units/shafts.py                            no weapon goes through its man

It needs NumPy, Pillow and the repository's history (the stone base comes from an old pack). footman.py makes the men; here is what they
wear, carry and do, after their own paintings and these finds and texts. Same bytes with NumPy 1.26 and Pillow 10.2 on Linux x86-64.

Spearman: linen tunics woven to shape, with coloured bands at neck and shoulders (Met 447842; V&A fragments), though those are later.
Hoplite: a Corinthian helmet from Olympia (Met 20.52.2); shield held by armband (porpax) and cord (antilabe); a linen cuirass whose
shoulder pieces are fixed behind and laced on the chest.
Phalangite: Asclepiodotus, Tactics 5: a bronze Macedonian shield eight palms across, not too hollow. Its circles are those of the
Ptolemaic mould in the Allard Pierson Museum. Ours is 50 cm, not the 64 to 66 of the finds, or it would touch the pike.
Legionary: banded armour after the Corbridge hoard; helmet with brow and neck guard after British Museum 1950,0706.1; the shield's
height and its deep curve after the one from Dura-Europos (Yale 1933.715: 105.5 cm high, 30 deep), a little flatter and wider.
Barbarian Spearman: Tacitus, Germania 17 for the pelts and the cloak held by a clasp, and 6 for shield and short spear."""
import argparse, hashlib, json, sys, tempfile
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1] / 'rests')]
import footman as F  # noqa: E402
import steps  # noqa: E402
import throwers  # noqa: E402
from walk import walked  # noqa: E402
from footman import (B, CHEST_AT, CLOAK, HEAD_AT, HEM, HIPS, MOST, ROOT, SHIELD, WEAPON, across, around, bent, bump, closed, facing, grid, hanging,  # noqa: E402
                    mix, noise, ring, share, skull, smooth, tone, trunk, tube, unit)

STEEL, BRASS, BRONZE, IRON = (138, 143, 152), (196, 146, 62), (186, 134, 66), (120, 122, 128)
LINEN, RED, CRIMSON, LEATHER, WOOD = (222, 206, 172), (170, 34, 28), (134, 20, 20), (110, 64, 38), (146, 92, 50)
GOLD, HAIR, MADDER = (226, 168, 58), (62, 42, 30), (142, 62, 46)


# --- Paint ----------------------------------------------------------------------------


def metal(colour, seed, wear=.12, top=1.18, low=.42):
    """Worn metal: lit from above, with soft blotches and fine scratches."""
    def paint(u, v):
        n = noise(seed, u.shape, (6, 8)) * .55 + noise(seed + 1, u.shape, (22, 30)) * .3 + noise(seed + 2, u.shape, (70, 12)) * .15
        return tone(colour, top - low * v + wear * 3 * (n - .5))
    return paint


def cloth(colour, folds, seed, soft=1., hem=None, trim=None):
    """Hanging cloth: folds that start at the top at uneven places and open downwards."""
    def paint(u, v):
        n = noise(seed, u.shape, (3, 16)) - .5
        weave = noise(seed + 1, u.shape, (60, 90)) - .5
        a = 2 * np.pi * (folds * u + .55 * n * (1 - .6 * v))
        crest, deep = .5 + .5 * np.cos(a), bump(np.sin(a / 2 + .8), 0, .3)
        out = tone(colour, 1. + soft * (.26 * (crest - .5) * (.35 + v) - .4 * deep * (.25 + .75 * v) - .22 * bump(v, 0, .1)) + .1 * n + .07 * weave)
        if hem:
            out = mix(out, tone(trim or colour, .8 + .3 * crest), smooth(np.abs(v - hem[0]), hem[1], hem[1] - .015))
        return mix(out, tone(colour, .55), .5 * bump(v, 1, .02))
    return paint


def leather(seed, colour=LEATHER, studs=0, stud=BRASS):
    def paint(u, v):
        n = noise(seed, u.shape, (4, 30)) * .5 + noise(seed + 1, u.shape, (9, 80)) * .5
        out = tone(colour, 1.05 + .25 * (n - .5) - .45 * bump(v, 0, .14) - .5 * bump(v, 1, .14) + .2 * bump(v, .24, .1))
        if studs:
            d = np.hypot((u * studs % 1 - .5) * 1.6, (v - .5) * 1.4)
            out = mix(out, tone(stud, 1.25 - .9 * d), smooth(d, .36, .28))
        return out
    return paint


def rod(bands, seed):
    """A shaft: (share of the length where it starts, colour), its grain along it."""
    def paint(u, v):
        n = noise(seed, u.shape, (16, 9)) * .4 + noise(seed + 1, u.shape, (5, 18)) * .6
        light = 1. + .28 * (n - .5) + .14 * np.cos(2 * np.pi * u)
        out = np.zeros((*u.shape, 3))
        for start, colour in bands:
            out[v >= start] = tone(colour, light)[v >= start]
        for start, _ in bands[1:]:
            out = mix(out, out * .45, bump(v, start, .003))
        return out
    return paint


def blade(colour, seed):
    """A blade seen flat: bright edges and a rib down the middle. u goes round it."""
    def paint(u, v):
        q = np.abs(np.sin(2 * np.pi * u))
        n = noise(seed, u.shape, (12, 5)) - .5
        return tone(colour, .92 + .2 * n + .5 * smooth(q, .8, 1.) - .3 * bump(q, .12, .1) + .35 * bump(q, 0, .06))
    return paint


def sandal(strap, sole=(84, 52, 32), high=False):
    """Bare foot and straps. u goes across the foot, v from heel to toe; the last rows are the sole's edge."""
    def paint(u, v):
        y, x = v * 5.7 - 1.35, (u - .5) * 2
        n = noise(23, u.shape, (12, 9)) - .5
        out = tone(F.SKIN, 1.02 + .12 * n - .3 * smooth(np.abs(x), .6, 1))
        toe = (np.abs(x) * 0 + (u * 7.2) % 1)
        out = mix(out, tone(F.SKIN, .5), .8 * smooth(np.minimum(toe, 1 - toe), .16, .03) * smooth(y, 3.05, 3.4) * smooth(np.abs(x), .72, .64))
        out = mix(out, tone(F.SKIN, 1.3), .5 * bump(y, 3.95, .16) * smooth(np.minimum(toe, 1 - toe), .2, .4) * smooth(np.abs(x), .66, .55))
        band = np.maximum.reduce([smooth(np.abs(y - q - w * np.abs(x)), t, t - .1) for q, w, t in ((2.75, -.5, .24), (1.75, -.5, .2), (.95, -.4, .2), (.2, -.2, .22), (-.75, .1, .3))])
        band = np.maximum(band, smooth(np.abs(x), .13, .07) * smooth(y, 3.4, 3.1) * smooth(y, -.2, .1))
        band = np.maximum(band, smooth(np.abs(x), .74, .82))
        out = mix(out, out * .55, smooth(np.maximum(band, 0), .0, .3) * (1 - band))
        out = mix(out, tone(strap, 1.05 + .3 * n), band)
        return np.where((v > .975)[..., None], tone(sole, 1. + .2 * n), out)
    return paint


def planks(seed, colour=WOOD, many=6, rim=(96, 58, 34), across_=False):
    """A round shield's boards, in a rim of raw hide. The patch is the shield seen flat."""
    def paint(u, v):
        x, y = (u - .5) * 2, (v - .5) * 2
        x, y = (y, x) if across_ else (x, y)
        r = np.hypot(x, y)
        k = np.floor((x + 1) * many / 2)
        grain = noise(seed, u.shape, (6, 90)) if not across_ else noise(seed, u.shape, (90, 6))
        n = noise(seed + 1, u.shape, (14, 14)) - .5
        edge = np.abs((x + 1) * many / 2 - k - .5)
        out = tone(colour, 1.02 + .1 * np.sin(k * 2.7) + .34 * (grain - .5) + .14 * n - .5 * smooth(edge, .44, .5) - .16 * bump(r, .9, .1))
        for q, w in ((-.32, .5), (.55, -.4)):  # A few old cracks.
            out = mix(out, tone(colour, .35), .7 * bump(x, q + .02 * np.sin(9 * y), .008) * smooth(np.abs(y - w), .3, .1))
        nail = np.hypot((np.arctan2(y, x) / (2 * np.pi) * 26) % 1 - .5, (r - .945) * 9)
        out = mix(out, tone(rim, 1.05 + .3 * n + .25 * bump(r, .93, .02)), smooth(r, .885, .9))
        return mix(out, tone(BRONZE, 1.), smooth(nail, .26, .18))
    return paint


# --- Things to wear and carry -----------------------------------------------------------


def pick(level, *of):
    return of[level]


def garment(rows, level, box, bones, columns, folds=0, deep=0., vs=None, inside=None, power=2.35, gloss=0, us=None, from_=.2):
    """A closed skin round trunk or hips. `rows` as in around(); each fold stands out by `deep` at the lower edge."""
    n = columns[level]
    P = around(rows, n, power)
    if folds and n >= 3 * folds:
        a = np.linspace(0, 2 * np.pi * folds, n + 1)
        down = np.linspace(from_, 1, len(rows))[:, None]
        way = unit((P - P[:, :-1].mean(1, keepdims=True)) * [1, 1, 0])
        P = P + way * (deep * down * np.cos(a + .6 * np.sin(a / folds * 3)))[..., None]
    h = np.array([r[0] for r in rows])
    vs = (h[0] - h) / (h[0] - h[-1]) if vs is None else vs
    return grid(P, box, bones(P), us=us, vs=vs, inside=P[:, :-1].mean(1) if inside is None else inside, gloss=gloss)


def on_trunk(P):
    return trunk(P[..., 2] - HIPS[2])


def on_head(n):
    return {'Head': 1.}


def sleeve(man, s, level, box, rows, columns, folds=0, deep=0., grow=0.):
    """Cloth or plate round an upper arm: rows of (share of the way to the elbow, girth, how far it hangs, share of the chest)."""
    S, E, W, hinge, fold = bent(man, s)
    way = unit(E - S)
    down = across(np.array([0, 0, -1.]) + .02 * fold, way)
    slack = np.linalg.norm(np.array([0, 0, 1.]) - way * way[2])  # Round an arm that hangs, cloth hangs close.
    n = columns[level]
    a = np.linspace(0, 2 * np.pi, n + 1)
    a[-1] = 0
    wave = 1 + (deep * np.cos(folds * a) if folds and n >= 2.5 * folds else 0 * a)
    P, mid, last = [], [], int(np.argmax([r[0] for r in rows]))
    out = man.rest[B['spine_03']][:3, :3] @ [(1 if s == 'l' else -1) * .97, 0, -.24]  # Within the shoulder it runs straight into the chest.
    for i, (t, r, low, _) in enumerate(rows):
        low = low * slack
        turn = smooth(t, -.15, .3)
        axis = unit(out * (1 - turn) + way * turn)
        below = across(down, axis)
        q = S + (way if t > 0 else out) * F.UPPER * t + below * low * .5
        k = 1 + (wave - 1) * i / (len(rows) - 1)
        c, top = np.cos(a), min(r, 1.62) + low * .5 - (.2 if i > last else 0)
        P.append(q + np.multiply.outer(np.sin(a) * k * r, np.cross(below, axis)) + np.multiply.outer(c * k * np.where(c > 0, r + low * .5, top), below))
        mid.append(q)
    up = np.array([r[3] for r in rows])
    w = share(len(rows), {'spine_03': up, f'upperarm_{s}': 1 - up})
    ts = np.array([r[0] for r in rows])
    return grid(np.array(P), box, np.repeat(w, n + 1, 0), vs=np.clip((ts - ts[0]) / (np.max(ts) - ts[0]), 0, 1), inside=np.array(mid))


def flat_dish(radius, rows, n, box, bones, back=False, gloss=0):
    """A round shield's face, or its back: rows of (share of the radius, how far ahead) from the middle out."""
    a = np.linspace(0, 2 * np.pi, n + 1)
    a[-1] = 0
    r, y = np.array(rows, float).T
    P = np.stack([np.multiply.outer(r * radius, np.sin(a)), np.repeat(y[:, None], n + 1, 1), np.multiply.outer(r * radius, np.cos(a))], -1)
    m = grid(P, box, bones, inside=[0, 60. if back else -60., 0], gloss=gloss)
    # Its paint is the shield seen from ahead.
    x, z = m.v['p'][:, 0] / radius, m.v['p'][:, 2] / radius
    k = np.minimum(1, .985 / np.maximum(np.hypot(x, z), 1e-6))
    uv = np.stack([.5 + .5 * x * k * (1 if back else -1), .5 - .5 * z * k], 1)
    bx, by, bw, bh = box
    m.v['uv'] = np.rint((uv * [bw - 6, bh - 6] + [bx + 3, by + 3]) / F.SHEET * 65535)
    return m


def shaft(sheet, name, bands, seed, pieces, level, gloss=0, n=(7, 5, 4)):
    """A straight weapon along its own frame: (height, girth) or (height, across, thick)."""
    box = sheet.patch(name, 48, 300, rod(bands, seed))
    p = np.array([[0, 0, q[0]] for q in pieces], float)
    r = [(q[1], q[-1]) for q in pieces]
    return tube(p, r, n[level], box, {WEAPON: 1.}, gloss, look=[0, 1., 0])


def in_frame(man, bone, meshes):
    return [m.move(man.rest[bone]) for m in meshes]


# --- The Spearman: a levy in a plain belted tunic -----------------------------------------


def levy_head(level, sheet):
    out = [F.head(level, sheet.patch('face', 200, 170, F.face(beard=HAIR)), .85)]
    n = pick(level, 22, 13, 8)
    a = np.linspace(-np.pi, np.pi, n + 1)
    far = np.abs(a) / np.pi  # 0 ahead, 1 behind.
    edge = 4.5 - .25 * bump(far, 0, .1) - 1.75 * smooth(far, .2, .36) - 1.1 * smooth(far, .36, .42) + .9 * bump(far, .45, .05) - 1.3 * smooth(far, .5, .75)
    P, steps = [], np.linspace(0, 1, pick(level, 9, 5, 4))
    rough = np.random.default_rng(4)
    for i, t in enumerate(steps):
        z = 5.64 + (edge - 5.64) * t ** 1.25
        q = skull(a * 2.05, z, grow=.42 - .2 * smooth(t, .85, 1) - .12 * smooth(far, .3, .1) * t)
        if level == 0 and 0 < t:
            k = rough.random(n + 1) - .5
            k[-1] = k[0]
            q = q + (q - [0, .1, 3.2]) * (.075 * k)[:, None]
        P.append(q + HIPS + HEAD_AT)

    def curls(u, v):
        lock = np.sin(2 * np.pi * (u * 15 + 1.6 * noise(63, u.shape, (6, 12)) + v * 1.2))
        return F.strands(HAIR, u, v, 61, (10, 66)) * (.82 + .24 * smooth(lock, -.4, .9) - .22 * smooth(v, .88, 1.))[..., None]

    out.append(grid(closed(P, (True, False)), sheet.patch('hair', 220, 120, curls), {'Head': 1.}, vs=np.r_[0, steps], inside=HIPS + HEAD_AT + [0, .1, 3.]))
    if level == 0:
        for x in (-1, 1):
            r = [ring(HIPS + HEAD_AT + [x * (1.92 + o), -.28 - .1 * o, 2.35], np.array([0, 1., 0]), np.array([0, 0, 1.]), .42 * k, .66 * k, 6) for o, k in ((0, .8), (.22, 1.), (.3, .6))]
            m = grid(closed(r, (False, True)), sheet.patch('face'), {'Head': 1.}, us=np.full(7, .5 + 1.2 / 7.8), vs=np.array([.4, .41, .42, .43]))
            out.append(m)
    return out


def levy(man, level, sheet, close=None):
    legs = F.legs(level, sheet.patch('leg', 130, 210, F.leg_paint), sheet.patch('foot', 84, 150, sandal((116, 68, 40))))
    if close is not None:
        legs.extend(close.sandals(sheet))
    head = levy_head(level, sheet) if close is None else close.head(sheet)
    plain = [*legs, *head, F.neck(level, sheet.patch('neck', 90, 60, lambda u, v: tone(F.SKIN, .98 - .1 * v - .3 * bump(v, .1, .2) + .16 * (noise(3, u.shape, (6, 8)) - .5) + .1 * bump(np.abs(u - .5), .06, .02) * smooth(v, .3, .8))))]
    linen = (218, 203, 172)

    def tunic(u, v):
        """Unbleached linen, drawn in by the belt: folds fan from the shoulders and gather over it."""
        x, n = np.abs(u - .5) * 2, noise(41, u.shape, (5, 14)) - .5
        out = cloth(linen, 11, 42, .5)(u, v)
        s = (u - .5) * 28
        drape = bump(v - .2 - .016 * s ** 2 + .1 * n, 0, .028) + .8 * bump(v - .33 - .02 * s ** 2 + .12 * n, 0, .03)
        out = mix(out, tone(linen, .62), .16 * drape * smooth(np.abs(s), 4.6, 2.))
        gather = bump(np.sin(u * 2 * np.pi * 15 + 3 * n), 1, .5) * smooth(v, .62, .95)
        out = mix(out, tone(linen, .55), .62 * gather)
        out = mix(out, tone(linen, 1.22), .35 * smooth(x, .5, .2) * bump(v, .25, .2))
        band = bump(v, .03, .024) + bump(np.abs(s), 3.1, .2) * smooth(v, .02, .06)  # Woven bands, from the neck and over each shoulder.
        return mix(out, tone(MADDER, 1.05 + .3 * n), .86 * np.clip(band, 0, 1))

    box = sheet.patch('tunic', 300, 150, tunic)
    rows = [(13.5, 2.05, 1.5, 1.95), (13.25, 2.9, 1.9, 2.3), (12.6, 4.35, 2.35, 2.6), (11.2, 5.2, 2.8, 2.85), (9.4, 5.0, 3.15, 3.05), (7.2, 4.6, 3.2, 2.95), (5.2, 4.45, 3.15, 2.95),
            (3.9, 4.75, 3.5, 3.3), (3.1, 4.7, 3.5, 3.3), (2.7, 4.0, 2.9, 2.75)]
    rows = rows if level == 0 else [rows[i] for i in ((0, 2, 3, 5, 7, 9) if level == 1 else (0, 2, 4, 9))]
    plain.append(garment(rows, level, box, on_trunk, (24, 14, 8)) if close is None else close.drape(rows, box, False))
    if close is not None:
        plain.append(close.collar(sheet))
    if level < 2:  # The lining at the neck.
        P = around([(13.5, 2.05, 1.5, 1.95), (12.9, 1.75, 1.3, 1.7)], pick(level, 24, 14, 8))
        plain.append(grid(P, box, on_trunk(P), vs=np.array([.0, .02]), inside=HIPS + [0, 0, 13.2], inward=True))
    skirt = [(2.9, 3.95, 2.85, 2.7), (1.4, 4.75, 3.45, 3.4), (-1.5, 5.2, 3.75, 3.8), (-4.6, 5.55, 4.1, 4.1), (-7.3, 5.75, 4.35, 4.35)]
    skirt = skirt if level == 0 else skirt[::2]
    linen_low = sheet.patch('skirt', 300, 120, cloth(linen, 13, 44, 1., hem=(.955, .03), trim=MADDER))
    plain.append(garment(skirt, level, linen_low, hanging, (52, 20, 10), 13, .2) if close is None else close.drape(skirt, linen_low, True))
    # The close linen has deeper pleats. Keep its lining inside the troughs.
    hem = skirt if close is None else [(-7.3, 5.27, 3.87, 3.87)]
    lined(plain, hem, level, linen_low, (26, 12, 8), 1.6)
    belt = sheet.patch('belt', 200, 24, leather(12, (104, 58, 34)))
    P = around([(3.25, 4.15, 3.02, 2.9), (3.15, 4.4, 3.28, 3.12), (2.35, 4.45, 3.3, 3.15), (2.2, 4.15, 3.02, 2.9)] if level < 2 else [(3.2, 4.4, 3.28, 3.1), (2.2, 4.45, 3.3, 3.15)], pick(level, 20, 12, 8))
    if close is not None:
        P = around([(3.26, 4.19, 3.08, 2.92), (3.13, 4.49, 3.36, 3.2),
                    (2.31, 4.54, 3.4, 3.24), (2.16, 4.28, 3.12, 3.)], 32)
    plain.append(grid(P, belt, on_trunk(P)))
    if level < 2:  # Its knot, and two ends that hang down.
        if close is not None:
            plain.extend(close.knot(belt))
        ends = ((.5, .75, -1.9), (.75, 1.55, -1.2)) if close is None else ((.54, .71, .12), (.8, 1.39, .53))
        for x0, x1, z in ends:
            way = [HIPS + q for q in ([x0, 3.42, 2.7], [(x0 + x1) / 2, 3.95, 1.2], [x1, 4.15, z])]
            plain.append(tube(way, [(.34, .16), (.3, .13), (.34, .1)], 4, belt, {'pelvis': 1.}, look=[0, 1., 0], power=4, start=45))
        plain.append(tube([HIPS + q for q in ([.2, 3.4, 2.75], [.62, 3.75, 2.78], [1.05, 3.4, 2.8])], [.3, .48, .3], 5, belt, {'pelvis': 1.}))
    F.set_up(man, plain)
    limb = []
    for s in 'lr':
        if close is not None:
            limb.extend(close.arm(man, sheet, s))
        else:
            limb.append(F.arm(man, s, level, sheet.patch('arm', 100, 230, F.arm_paint), start=.42, lean=.93))
            limb += F.fist(man, s, level, sheet.patch('fist', 130, 80, F.fist_paint), .5)
        rows = [(-.4, .5, .5, 1.), (-.18, 1.3, .5, .95), (.08, 1.72, .7, .6), (.36, 1.98, 1.1, .1), (.62, 2.12, 1.6, 0.), (.6, 1.88, 1.5, 0.), (.4, 1.6, .6, 0.)]
        rows = rows if level == 0 else [rows[i] for i in ((0, 2, 4, 6) if level == 1 else (0, 2, 4))]
        if close is not None:
            # Keep the turned edge near the cuff. A long rigid lining pierces the
            # shoulder blend when the upper arm rises for a strike.
            rows = [(-.4,.5,.5,1.), (-.18,1.17,.48,.95), (.08,1.58,.63,.6),
                    (.36,1.88,1.04,.1), (.62,2.12,1.6,0.), (.604,1.83,1.36,0.), (.555,1.38,.75,0.)]
        limb.append(sleeve(man, s, level, sheet.patch('sleeve', 160, 80, cloth(linen, 7, 47, .8, hem=(.955, .035), trim=MADDER)), rows, (14, 9, 6) if close is None else close.sleeve, 5, .05 if close is None else .145))
    # Spear: a leaf-shaped bronze head with a socket, on an ash shaft.
    spear = [(-25.2, .3), (-25., .46), (0, .5), (12.6, .44), (12.7, .56), (15., .46), (16.1, 1.12, .24), (18.2, .8, .18), (20.6, .03, .02)]
    spear = spear if level == 0 else [spear[i] for i in (1, 2, 4, 6, 8)]
    limb += in_frame(man, WEAPON, [shaft(sheet, 'spear', [(0, (112, 70, 42)), (.02, WOOD), (.826, BRONZE), (.9, (206, 170, 104))], 81, spear, level)] if close is None else close.spear(sheet))
    shield = round_shield(level, sheet, 8.4) if close is None else close.shield(sheet)
    limb += in_frame(man, SHIELD, shield)
    return plain + limb


def lined(out, rows, level, box, columns, up):
    """The inside of a skirt's hem, so that nobody sees through it from below."""
    if level < 2:
        h, wide, front, back = rows[-1]
        P = around([(h + .02, wide - .16, front - .16, back - .16), (h + up, wide - .5, front - .5, back - .5)], columns[level])
        out.append(grid(P, box, hanging(P), vs=np.array([.9, .8]), inside=P[:, :-1].mean(1), inward=True))


def round_shield(level, sheet, radius, tall=1., paint=None, iron=BRONZE, size=(210, 210), light=False):
    """Boards, a hide rim and a metal boss. He holds a bar across the hollow behind the boss.
    `light`: the farther copies keep the outline and the bulge, and leave out the steps in the rim."""
    light = light and level > 0
    front, back = sheet.patch('boards', *size, paint or planks(71)), sheet.patch('behind', 150, 150, planks(75, (128, 82, 46), across_=False))
    n, one = pick(level, 28, 16, 10), {SHIELD: 1.}
    out = [flat_dish(radius, [(0, 1.62), (.5, 1.5), (.9, 1.24), (.93, 1.38), (1., 1.24), (1.005, .98)] if level < 2 and not light else [(0, 1.62), (.55, 1.47), (.93, 1.38), (1.005, .98)] if level < 2 else [(0, 1.62), (1., 1.2)], n, front, one),
           flat_dish(radius, [(0, 1.25), (.9, .92), (1.005, .98)] if level < 2 and not light else [(0, 1.25), (1.005, .98)] if level < 2 else [(0, 1.15), (1., 1.18)], n, back, one, back=True)]
    for m in out:
        m.v['p'][:, 2] *= tall
    boss = sheet.patch('boss', 60, 40, metal(iron, 73, .14, 1.35, .7))
    a = pick(level, 14, 9, 6)
    rows = [(2.05, 1.5), (1.95, 1.78), (1.35, 1.85), (1.28, 2.2), (.9, 2.75), (.4, 3.02)] if level == 0 else [(1.95, 1.6), (1.3, 1.9), (.7, 2.85)][::2 if light and level == 2 else 1]
    rings = [ring(np.array([0, y, 0]), np.array([1., 0, 0]), np.array([0, 0, 1.]), r, r, a) for r, y in rows]
    out.append(grid(closed(rings, (False, True)), boss, one, vs=np.linspace(1, 0, len(rings) + 1), inside=[0, 1., 0], gloss=100))
    if level < 2:
        bar = sheet.patch('bar', 24, 60, leather(29, (120, 78, 44)))
        n = 2 if light else 1
        out.append(tube([[-3.4, .95, 0], [-2., .25, 0], [0, 0, 0], [2., .25, 0], [3.4, .95, 0]][::n], [(.4, .4), (.42, .4), (.45, .45), (.42, .4), (.4, .4)][::n], 4 if light else 5, bar, one))
    return out


LEVY = dict(hip=(-.3, -.2, 22.7), hips=(0, 0, -8), chest=(-1, -1, -12), head=(-4, 0, 10), fl=(4.1, 1.7, 0), fr=(-3.8, -1.4, 0), tl=(24, 0), tr=(-34, 0),
            grip=(-9.3, 3.9, 28.2), point=(-.035, -.02, 1), er=(-.75, -.75, -.7), left=(5.8, 4.8, 26.2), face=(.55, .85, .06), rise=(.05, 0, 1), el=(.7, -.9, -.3))


def levy_clips(man):
    level = dict(point=(.16, 1, .02))
    strike = [(0, {}),
              (.1, dict(hip=(-.9, -1.3, 22.2), hips=(-2, 0, -20), chest=(-5, -2, -34), head=(-2, 0, 4), grip=(-9.6, .4, 26.8), point=(.05, .62, .78), left=(8.2, 7.2, 25.2), face=(.25, .96, .06))),
              (.22, dict(hip=(-1.3, -2.1, 21.7), hips=(-3, 0, -28), chest=(-7, -3, -46), head=(0, 0, 2), grip=(-9.2, -4.2, 25.6), er=(-1, -.5, .1), left=(6.4, 9., 26.2), face=(.12, .98, .1), **level)),
              (.35, dict(hip=(.6, 2.6, 21.2), hips=(9, 2, 14), chest=(20, 3, 30), head=(8, 0, 4), fl=(3.6, 4.6, 0), fr=(-3.4, -1.6, 0), tr=(-40, 24), tl=(12, 0), grip=(-3.8, 11.8, 27.2), er=(-1, .2, .3), left=(9.8, 1.6, 25.4), face=(.7, .7, .05), **level)),
              (.44, dict(hip=(.7, 2.9, 21.1), hips=(10, 2, 15), chest=(22, 3, 32), head=(8, 0, 4), fl=(3.6, 4.6, 0), tr=(-40, 26), tl=(12, 0), fr=(-3.4, -1.6, 0), grip=(-3.4, 12.2, 27.), er=(-1, .2, .3), left=(10., 1.2, 25.2), face=(.74, .66, .05), **level)),
              (.6, dict(hip=(-.2, .3, 22.1), hips=(0, 0, -10), chest=(2, 0, -14), head=(2, 0, 4), fl=(3.7, 2.4, 0), tl=(18, 0), tr=(-36, 4), grip=(-8.4, 2.4, 26.4), er=(-1, -.3, .1), left=(7.8, 7.2, 25.6), face=(.3, .95, .06), point=(.1, 1, .16))),
              (.78, dict(hip=(-.5, -.6, 22.5), chest=(-3, -1, -20), grip=(-9.4, 3.2, 27.8), point=(-.02, .32, .95), left=(6.2, 5.6, 26.2), face=(.48, .88, .06))),
              (1, {})]
    return [('march', man.clip(*stride(LEVY, dict(grip=(-9.3, 3.8, 29.3), left=(5.8, 5.8, 26.2)))), LOOP), ('strike', man.clip(strike, 61, 21), BLOW), ('fall', man.clip(falls(man, LEVY), 40, 21), DROP)]


# --- What soldiers wear ---------------------------------------------------------------------


CAP = HIPS + HEAD_AT  # Helmets are drawn from the joint of the head.


def soldier_head(level, sheet, beard, most=9., spots=None):
    return [F.head(level, sheet.patch('face', 200, 170, F.face(.3, beard)), .7 if beard else 0., most, spots)]


def bowl(level, box, hem, wide, front, back, top, crown, columns=(26, 15, 9), steps=(8, 5, 4), swell=None, gloss=130):
    """A helmet's skull. `hem` gives the height of its edge for the share of the way from brow (0) to nape (1)."""
    n = columns[level]
    a = np.linspace(-np.pi, np.pi, n + 1)
    a[-1] = -np.pi
    far = np.abs(a) / np.pi  # Column 0 is the nape.
    edge, P, ts = hem(far), [], np.linspace(0, 1, steps[level])
    for t in ts:
        z = top + (edge - top) * t
        q = np.clip((z - crown) / (top - crown), 0, 1)
        r = np.sqrt(np.maximum(1 - q ** 2.3, 0)) if t else np.zeros(n + 1)
        r = r * (1 + (swell(far, t) if swell else 0))
        P.append(np.stack([wide * np.sin(a) * r, np.where(np.cos(a) > 0, front, back) * np.cos(a) * r + .2, np.broadcast_to(z, a.shape)], 1) + CAP)
    return grid(np.array(P), box, {'Head': 1.}, vs=ts, inside=CAP + [0, .2, crown - .5], gloss=gloss), np.array(P[-1])


def cheek(level, box, side, rows, wide=2.28, lift=.0, thick=2):
    """A cheek piece on its hinge: rows of (height, rear edge, front edge), laid round the jaw. Its edge
    has thickness in the copies nearer than `thick`."""
    rows = rows if level == 0 else rows[::2] if level == 1 else [rows[0], rows[len(rows) // 2], rows[-1]]
    P, k = [], pick(level, 5, 3, 2)
    for z, a, b in rows:
        y = np.linspace(a, b, k)
        w = wide - .30 * smooth(z, 1.6, -.4)
        x = w * np.sqrt(np.maximum(1 - ((y - .1) / 3.) ** 2, 0)) + lift
        P.append(np.stack([side * x, y + .2, np.full(k, z)], 1) + CAP)
    P = np.array(P)
    out = [grid(P, box, {'Head': 1.}, inside=CAP + [0, 0, 1.5], gloss=120)]
    if level < thick:
        loop = np.concatenate([P[0], P[1:, -1], P[-1, -2::-1], P[-2::-1, 0]])
        out.append(grid(np.array([loop, loop + (CAP + [0, .3, 1.5] - loop) * [.1, .1, .0]]), box, {'Head': 1.}, vs=np.array([.02, .0]), inside=loop.mean(0)))
    return out


def crest(level, box, inner, high, start, stop, thick, middle=(.2, 2.9), light=False):
    """What stands along the middle of a helmet, from ahead (0 degrees) over the top (90) to behind. `inner` is the skull's half
    length and height there, and `high` how far it stands up for the share of the way."""
    t = np.linspace(0, 1, pick(level, 15, 8 if light else 9, 5))
    a = np.radians(start + (stop - start) * t)
    h = high(t)
    P = []
    for x, k in ((-thick * .5, 0), (-thick, .5), (-thick * .6, .92), (0, 1), (thick * .6, .92), (thick, .5), (thick * .5, 0)):
        P.append(np.stack([np.full(len(a), x), middle[0] + (inner[0] + h * k) * np.cos(a), middle[1] + (inner[1] + h * k) * np.sin(a)], 1) + CAP)
    P = np.array(P).transpose(1, 0, 2)
    mid, some = P[:, [0, 6]].mean(1) + (P[:, 3] - P[:, 0]) * .4, [0, 1, 3, 5, 6] if light and level else slice(None)
    return grid(P[:, some], box, {'Head': 1.}, us=np.array([0, .5, .9, 1, .9, .5, 0])[some], inside=mid)


def strips(many, colour, tip, seed, end=.8, stud=True, trim=None):
    """Stiff strips side by side, each with an edge, and a metal end or a fringe."""
    def paint(u, v):
        t = u * many % 1
        edge, k = np.minimum(t, 1 - t), np.floor(u * many)
        n = noise(seed, u.shape, (8, many)) * .5 + noise(seed + 1, u.shape, (30, many * 5)) * .5
        out = tone(colour, .95 + .07 * np.sin(k * 5.1) + .16 * smooth(edge, .06, .3) + .2 * (n - .5) + .06 * v - .4 * bump(v, 0, .1))
        if trim:
            out = mix(out, tone(trim, 1.), smooth(np.minimum(edge, (1 - v) * .8), .17, .12))
        if tip:
            out = mix(out, tone(tip, 1.2 - .6 * np.abs(v - .9) / .1 * .5 + .14 * (n - .5)), smooth(v, end, end + .02))
            out = mix(out, tone(tip, .45), bump(v, end, .012))
        if stud:
            d = np.hypot(t - .5, (v - end + .17) * 2.4)
            out = mix(out, tone(tip or BRASS, 1.25 - 1.6 * d), smooth(d, .17, .12))
        return mix(out, tone((60, 38, 26), .8), smooth(edge, .07, .035))
    return paint


def flaps(level, box, rows, many, bones=hanging, gap=.16, seed=0):
    """Strips that hang from the waist, each a little apart from the next and by turns nearer and farther out."""
    if level == 2:
        return garment([rows[0], rows[-1]], level, box, bones, (many, many, 10), us=np.linspace(0, 1, 11))
    out, turn = [], np.linspace(-np.pi, np.pi, many + 1)
    side = 2
    P = []
    for z, wide, front, back in rows:
        line = []
        for k in range(many):
            for j in range(side):
                q = turn[k] + (turn[k + 1] - turn[k]) * (gap / 2 + (1 - gap) * j / (side - 1))
                proud = 1 + .035 * (k % 2) * smooth(rows[0][0] - z, 0, 3)
                c, w = np.cos(q), np.sin(q)
                r = (np.abs(c) ** 2.2 + np.abs(w) ** 2.2) ** (-1 / 2.2) * proud
                line.append([wide * w * r, (front - back) / 2 + (front + back) / 2 * c * r, z])
        P.append(line)
    P = np.array(P) + HIPS
    z = np.array([r[0] for r in rows])
    for k in range(many):
        q = P[:, 2 * k:2 * k + 2]
        out.append(grid(q, box, bones(q), us=np.array([k + .04, k + .96]) / many, vs=(z[0] - z) / (z[0] - z[-1]), inside=q.mean(1) * [0, 0, 1] + HIPS * [1, 1, 0]))
    v = np.concatenate([m.v for m in out])
    at = np.cumsum([0] + [len(m.v) for m in out])
    return F.Mesh(v, np.concatenate([m.f + a for m, a in zip(out, at)]), np.concatenate([m.w for m in out]))


def greaves(level, box, light=False):
    """Bronze shells sprung round the shins: a knee cap with its rim, the calf's muscles, and a seam behind."""
    out, n = [], pick(level, 12, 7 if light else 8, 5)
    rows = [(-8.0, 1.52, 1.8, 1.1, .2), (-8.35, 1.6, 1.98, 1.2, .2), (-9.3, 1.56, 2.02, 1.35, .2), (-10.2, 1.46, 1.68, 1.5, .1), (-11.8, 1.55, 1.52, 1.98, 0), (-13.4, 1.5, 1.45, 1.88, 0),
            (-15.2, 1.16, 1.24, 1.36, 0), (-16.7, .98, 1.05, 1.12, 0), (-17.1, 1.08, 1.16, 1.22, 0)]
    rows = rows if level == 0 else [rows[i] for i in ((0, 2, 4, 6, 8) if light else (0, 2, 3, 4, 6, 8), (0, 4, 8) if light else (0, 3, 5, 8))[level - 1]]
    for s, x in (('l', 1), ('r', -1)):
        P = []
        for z, wide, front, back, mid in rows:
            q = HIPS + [F.HIP * x, mid, z]
            r = ring(q, np.array([1., 0, 0]), np.array([0, 1., 0]), wide, 1., n, start=180)
            d = (r - q)[:, 1]
            r[:, 1] = q[1] + np.where(d > 0, d * front + .12 * np.maximum(d, 0) ** 8, d * back)
            r[:, 2] += .55 * smooth(d, .3, 1) * (z > -8.2)
            P.append(r)
        P = np.array(P)
        z = np.array([r[0] for r in rows])
        out.append(grid(P, box, {f'calf_{s}': 1.}, vs=(-8. - z) / 9.1, inside=P[:, :-1].mean(1), gloss=120))
        if level == 0:
            lip = np.array([P[0], P[0] + (P[0][:-1].mean(0) - P[0]) * .22 - [0, 0, .5]])
            out.append(grid(lip, box, {f'calf_{s}': 1.}, vs=np.array([.0, .02]), inside=P[0][:-1].mean(0), inward=True))
    return out


def greave_paint(u, v):
    z, c, q = -8 - 9.1 * v, -np.cos(2 * np.pi * u), np.sin(2 * np.pi * u)
    out = metal(BRONZE, 91, .12, 1.14, .24)(u, v)
    out = mix(out, tone(BRONZE, 1.45), .7 * bump(c, 1, .015) * smooth(z, -10.4, -11) + .4 * bump(z, -9.1, .5) * smooth(c, .7, 1))
    out = mix(out, tone(BRONZE, .55), .75 * bump(np.hypot(q * 1.35, (z + 9.15) / 1.25), 1, .1) * smooth(c, 0, .3))
    out = mix(out, tone(BRONZE, .6), .6 * bump(z + 12.6 - 1.4 * c, 0, .2) * smooth(np.abs(q), .5, .8))
    for h in (-8.15, -16.95):
        out = mix(out, tone(BRONZE, 1.4), bump(z, h, .12))
        out = mix(out, tone(BRONZE, .5), .8 * bump(z, h - .3 * np.sign(h + 12) , .08))
    return mix(out, tone(BRONZE, .3), smooth(np.minimum(u, 1 - u), .022, .01))


def scarf(level, box, bones, high, wide, front, back, thick, dip, knot=None, columns=(18, 11, 7), sides=(7, 5, 4)):
    """Cloth wound round the neck, higher behind than ahead, and what hangs from its knot."""
    n, m = columns[level], sides[level]
    a = np.linspace(-np.pi, np.pi, n + 1)
    a[-1] = -np.pi
    c = np.cos(a)
    mid = np.stack([wide * np.sin(a), np.where(c > 0, front, back) * c, high - dip * (1 + c) / 2], 1) + HIPS
    out = unit((mid - mid[:-1].mean(0)) * [1, 1, 0])
    b = np.linspace(0, 2 * np.pi, m + 1)
    b[-1] = 0
    P = np.array([mid + thick * (1 + .12 * np.sin(5 * a + q)[:, None]) * (np.cos(q) * out + .9 * np.sin(q) * np.array([0, 0, 1.])) for q in b]).transpose(1, 0, 2)
    made = [grid(P, box, bones(P), inside=mid)]
    if knot and level < 2:
        for s in (-1, 1):
            P = np.array([[HIPS + [s * w + o * g, y - .15 * abs(o), z] for o in (-1, 0, 1)] for w, y, z, g in knot])
            made.append(grid(P, box, bones(P), inside=HIPS + [0, 0, knot[1][2]]))
    return made


def yoke(level, box, side, wide=(1.75, 4.5), tie=8.6, low=8.9, lift=.18, start=0., thick=2):
    """A stiff shoulder piece of a linen cuirass, from the back over the shoulder to where it is tied on the chest."""
    f = np.linspace(start, 1, pick(level, 13, 8, 5) if not start else pick(level, 7, 4, 3))
    way = np.array([(-2.95, low), (-3.05, 10.6), (-2.6, 12.1), (-1.2, 13.0), (.3, 13.05), (1.75, 12.45), (2.75, 11.1), (3.1, 9.9), (3.3, tie)])  # Ahead, height.
    along = np.linspace(0, 1, len(way))
    y, z = np.interp(f, along, way[:, 0]), np.interp(f, along, way[:, 1])
    top = bump(f, .47, .22)
    inner, outer = wide[0] - .35 * smooth(f, .7, 1) + .25 * top, wide[1] - 1.7 * smooth(f, .55, .95) - 1.0 * smooth(f, .3, 0)
    P = np.array([np.stack([side * (inner + (outer - inner) * t), y - .10 * t * np.sign(y), z - (1.05 * t ** 1.6) * top + 0 * f], 1) for t in (0, .5, 1)]) + HIPS
    mid = HIPS + [side * 2.6, 0, 9.5]
    way = unit(P - mid)
    P = P + way * lift
    w = on_trunk(P)
    arm = .22 * smooth(np.abs(P[..., 0] - HIPS[0]), 3.2, 4.6) * top
    w = w * (1 - arm)[..., None]
    w[..., B['upperarm_l' if side > 0 else 'upperarm_r']] += arm
    out = [grid(P, box, w, inside=mid)]
    if level < thick:
        rim = np.array([P[2], P[2] - way[2] * (lift + .15)])
        out.append(grid(rim, box, w[[2, 2]], vs=np.array([1., .985]), inside=mid))
    return out


def wrap(level, sheet, name, colour, rows, seed, shape=(320, 130), folds=16, deep=.22, columns=(56, 24, 12), hem=(.955, .035), trim=CRIMSON, strips_=False):
    """A tunic's skirt with its lining. Under strips, the farther copies keep only what shows below them."""
    box = sheet.patch(name, *shape, cloth(colour, folds, seed, 1.05, hem, trim))
    part = rows if level == 0 else [rows[i] for i in (([1, 2, 3], [2, 3]) if strips_ else ([0, 2, 3], [0, 3]))[level - 1]]
    vs = np.array([rows[0][0] - r[0] for r in part]) / (rows[0][0] - rows[-1][0])
    out = [garment(part, level, box, hanging, columns, folds, deep, vs)]
    lined(out, rows, level, box, (26, 12, 8), 1.6)
    return out


def shield_up(man):
    """Which way is up on a shield on his forearm, so that its device stands upright as he stands."""
    x, _, z = man.rest[SHIELD][:3, :3].T @ [0, 0, 1.]
    a = np.arctan2(x, z)
    return F.put(np.array([[np.cos(a), 0, np.sin(a)], [0, 1, 0], [-np.sin(a), 0, np.cos(a)]]), np.zeros(3))


def strapped(level, sheet, radius, rows, back, face, inside_, up, middle, gloss=0, cord=True):
    """A bowl of a shield on the forearm: the armband that the forearm goes through, and the cord in his fist (porpax and antilabe)."""
    n, one = pick(level, 26, 16, 10), {SHIELD: 1.}
    out = [flat_dish(radius, rows if level == 0 else rows[::2] + [rows[-1]] if level == 1 else [rows[0], rows[len(rows) // 2], rows[-1]], n, face, one, gloss=gloss),
           flat_dish(radius, back if level < 2 else [(0, back[0][1] - 1.4), back[-1]], n, inside_, one, back=True)]
    for m in out:
        m.move(up)
    if level < 2:
        band = sheet.patch('porpax', 50, 40, metal(BRONZE, 97))
        a = np.radians(np.linspace(-100, 100, pick(level, 9, 5)))
        hoop = [(-2.3, 2.3), *zip(1.5 * np.sin(a), .1 - 1.5 * np.cos(a)), (2.3, 2.3)]  # Round the forearm, and spread where it is riveted on.
        P = np.array([[(x * (1 + k * (abs(x) > 2)), y - middle[1], z + (.5 * np.sign(z)) * (abs(x) > 2)) for x, y in hoop] for z, k in ((-.95, .1), (.95, .1))])
        out.append(grid(P, band, one, inside=[0, .3 - middle[1], 0], gloss=90))
    if level == 0 and cord:
        cord = sheet.patch('cord', 24, 60, leather(29, (150, 40, 32)))
        z = F.FORE + F.PALM - middle[2]
        out.append(tube([[-2.6, .75 - middle[1] * .4, z - .5], [-1.4, -middle[1], z], [0, -middle[1], z], [1.4, -middle[1], z], [2.6, .75 - middle[1] * .4, z - .5]], [.2, .24, .26, .24, .2], 5, cord, one))
    for m in out:
        m.v['p'] += np.array(middle, 'f4')
    return out


# --- The Spartan Hoplite -----------------------------------------------------------------------


def corinthian(level, sheet):
    """A closed bronze helmet, beaten from one sheet: brow, almond eyes, a nose guard, and cheeks that come together before the mouth."""
    def paint(u, v):
        s, z = (u - .5) * 2, 6.2 - 7.4 * v  # Round the head, -1 to 1, and height.
        ax = np.abs(s)
        out = metal(BRONZE, 51, .13, 1.2, .3)(u, v)
        ridge = 3.5 + .55 * smooth(ax, .02, .16) - .5 * smooth(ax, .3, .55)
        out = mix(out, tone(BRONZE, 1.45), .8 * bump(z, ridge + .12, .07))
        out = mix(out, tone(BRONZE, .55), .8 * bump(z, ridge - .06, .07))
        out = mix(out, tone(BRONZE, .6), .6 * bump(z, -.75, .06))
        rivet = np.hypot((ax * 40) % 1 - .5, (z + .95) * 4)
        out = mix(out, tone(BRONZE, 1.4), .8 * smooth(rivet, .35, .2) * (ax > .13))
        return mix(out, tone(BRONZE, 1.5), .5 * bump(ax, 0, .012) * smooth(z, 5, 3.6) * smooth(z, 1.2, 1.5))

    box = sheet.patch('helmet', 270, 160, paint)
    half = pick(level, [0, 9, 9.01, 13, 18, 24, 30, 36, 43, 52, 64, 78, 94, 112, 130, 148, 165, 180], [0, 10, 10.01, 19, 29, 40, 58, 85, 120, 150, 180], [0, 12, 12.01, 40, 90, 140, 180])
    a = np.array([-q for q in half[:0:-1]] + list(half))
    ax = np.abs(a)
    hole = np.clip((ax - 9) / 34, 0, 1)
    top = np.where(ax < 9.005, 1.3, 2.72 + .42 * np.sin(np.pi * hole ** .8) * (ax < 43) + 0 * ax)  # The nose guard, then over the eyes.
    low = np.where(ax < 43, 2.72 - .62 * np.sin(np.pi * hole ** .7), 2.72)
    if level == 2:
        top, low = np.where(ax < 12.005, 1.3, 2.9), np.where(ax < 40, 2.2, 2.9)
    r = np.radians(a)

    def spot(z, out=0.):
        """The helmet's surface at each column's bearing: it narrows to the throat and flares at the nape."""
        z = np.broadcast_to(z, a.shape)
        q = np.clip((z - 3.2) / 3.0, 0, 1)
        k = np.sqrt(np.maximum(1 - q ** 2.25, 0))
        wide = (2.42 - .3 * smooth(z, 1.6, -.6)) * k
        front = (2.95 + .12 * smooth(z, 2.2, .4)) * k
        back = (2.72 - .5 * smooth(z, 2.4, .3) + .7 * smooth(z, .2, -1.1)) * k
        s, c = np.sin(r), np.cos(r)
        g = (np.abs(c) ** 2.15 + np.abs(s) ** 2.15) ** (-1 / 2.15)
        return np.stack([(wide + out) * s * g, np.where(c > 0, front + out + .2 * bump(ax, 0, 12) * smooth(z, 3.6, 2.2), back + out) * c * g + .2, z], 1) + CAP

    us = .5 + a / 360
    one = {'Head': 1.}
    ts = np.linspace(0, 1, pick(level, 8, 5, 4))
    P = np.array([spot(6.2 + (3.35 - 6.2) * t ** .8) for t in ts] + [spot(np.minimum(top, 3.2))])
    out = [grid(P, box, one, us=us, vs=(6.2 + CAP[2] - P[..., 2]) / 7.4, inside=CAP + [0, .2, 2.4], gloss=140)]
    # The cheeks, down to a point ahead, and the nape.
    side = np.where(ax > 9.005)[0]
    for part in (side[side < len(a) // 2], side[side > len(a) // 2]):
        foot = -1.0 - .55 * bump(ax, 22, 16) + .35 * bump(ax, 75, 25) - .2 * smooth(ax, 120, 160)
        rows = [spot(low + (foot - low) * t, .06 * (t == 1))[part] for t in np.linspace(0, 1, pick(level, 6, 4, 3))]
        P = np.array(rows)
        out.append(grid(P, box, one, us=us[part], vs=(6.2 + CAP[2] - P[..., 2]) / 7.4, inside=CAP + [0, .2, 1.], gloss=140))
        if level < 2:  # Thickness at the opening and round the hem.
            edge = P[:, 0 if part[0] > len(a) // 2 else -1]
            out.append(grid(np.array([edge, edge + (CAP + [0, 0, 1] - edge) * [.14, .14, 0]]), box, one, vs=np.array([.62, .6]), us=np.linspace(.4, .42, len(edge)), inside=edge.mean(0) + [0, 0, 0] + np.sign(edge.mean(0) - CAP) * [9, 0, 0], gloss=80))
    return out


def aspis_paint(u, v):
    """Worn cream with a large red lambda, in a bronze rim, as in the game's own painting of him."""
    x, y = (u - .5) * 2, (.5 - v) * 2
    r, n = np.hypot(x, y), noise(33, u.shape, (12, 12)) * .6 + noise(34, u.shape, (40, 40)) * .4 - .5
    out = tone((222, 206, 172), .98 + .26 * n + .08 * bump(np.hypot(x + .25, y - .3), 0, .4) - .2 * smooth(r, .5, .85))
    size = 4 * u.shape[1]
    im = Image.new('L', (size, size), 0)
    d = ImageDraw.Draw(im)
    lean = facing(0, 0, -7)[:2, :2]  # The shield hangs a little aslant on his arm, and the letter stands upright.
    at = lambda q: tuple((lean @ q * [1, -1] * .5 + .5) * size)  # noqa: E731
    for s, w in ((-1, .27), (1, .20)):  # A thin leg and a thick one, each on its foot.
        d.polygon([at(q) for q in ((-.06 * s, .64), (.07 * s, .64), (.52 * s, -.46), ((.52 - w) * s, -.46))], fill=255)
        d.polygon([at(q) for q in (((.44 - w) * s, -.45), (.60 * s, -.45), (.60 * s, -.54), ((.44 - w) * s, -.54))], fill=255)
    m = np.asarray(im.resize(u.shape[::-1], Image.LANCZOS)) / 255.
    worn = 1 - .45 * smooth(noise(35, u.shape, (56, 56)) * .6 + noise(36, u.shape, (14, 14)) * .4, .66, .8)
    out = mix(out, tone(RED, .9 + .35 * n), m * worn)
    out = mix(out, tone(BRONZE, 1.1 + .3 * n + .3 * bump(r, .93, .03)), smooth(r, .855, .87))
    out = mix(out, tone(BRONZE, .45), .8 * bump(r, .86, .012))
    dots = np.hypot((np.arctan2(y, x) / (2 * np.pi) * 44) % 1 - .5, (r - .935) * 11)
    return mix(out, tone(BRONZE, .6), .7 * bump(dots, .38, .1))


def hide(u, v):
    r = np.hypot(u - .5, v - .5) * 2
    n = noise(35, u.shape, (10, 10)) - .5
    out = tone((134, 84, 52), .95 + .3 * n - .2 * smooth(r, .5, .85))
    return mix(out, tone(BRONZE, .95 + .2 * n), smooth(r, .87, .89))


def hoplite(man, level, sheet):
    plain = [*soldier_head(level, sheet, (52, 34, 24), 1.5), *corinthian(level, sheet)]
    plain += F.legs(level, sheet.patch('leg', 130, 210, F.leg_paint), sheet.patch('foot', 84, 150, sandal((104, 60, 36))), True)
    plain += greaves(level, sheet.patch('greave', 130, 150, greave_paint))

    def plume(u, v):
        """Horsehair dyed red, in a bronze holder."""
        n = noise(71, u.shape, (110, 3)) * .6 + noise(72, u.shape, (46, 6)) * .4
        out = tone((178, 30, 26), .5 + .85 * n + .22 * u)
        out = mix(out, tone((70, 16, 16), 1.), .55 * smooth(np.sin(v * 95 + 3 * noise(73, u.shape, (12, 3))), .55, 1))
        out = mix(out, tone(BRONZE, 1.05 + .3 * np.cos(v * 200)), smooth(u, .2, .17))
        return mix(out, tone((50, 14, 12), 1.), bump(u, .22, .03))

    plain.append(crest(level, sheet.patch('crest', 80, 260, plume), (2.75, 3.05), lambda t: .4 + 2.7 * smooth(t, 0, .3) - .9 * smooth(t, .7, 1), 32, 232, .55, (.2, 2.95)))
    white = (232, 220, 192)

    def chest(u, v):
        """A stiff cuirass of glued linen, closed under his left arm, edged in red."""
        n = noise(31, u.shape, (6, 14)) * .5 + noise(32, u.shape, (40, 110)) * .5 - .5
        h, s = 12.9 - 10.9 * v, (u - .5) * 28
        out = tone(white, 1.03 - .12 * v + .2 * n - .1 * bump(np.abs(s), 7, 1.5))
        out = mix(out, tone(white, .72), .5 * bump(s, 6.7, .1))
        for q in (8.05, 4.4):
            out = mix(out, tone(RED, .95 + .4 * n), smooth(np.abs(h - q), .24, .18))
        for x in (-1, 1):  # The ends of the shoulder pieces, tied down on the breast; the cloak hides the rest.
            d = np.maximum(np.abs(s * x - 2.9 - .22 * (h - 8.8)) - 1., 8.75 - h)
            out = mix(out, tone(white, 1.12 + .2 * n), smooth(d, .06, -.02))
            out = mix(out, tone(RED, .95 + .4 * n), smooth(np.abs(d + .16), .16, .1))
            out = mix(out, tone(BRONZE, 1.2), smooth(np.hypot(s * x - 2.95, h - 9.35), .26, .2))
        key = (np.floor(s * 1.1) % 2 == 0) | (np.abs(h - 4.95) > .18)
        return mix(out, tone(RED, .9), .85 * smooth(np.abs(h - 4.95), .3, .24) * ~(key & (np.abs(h - 4.95) < .14)))

    rows = [(12.7, 2.5, 1.7, 2.1), (12.2, 3.6, 2.2, 2.5), (11.2, 4.35, 2.85, 2.85), (9.6, 4.6, 3.2, 3.0), (7.6, 4.55, 3.2, 2.95), (5., 4.35, 3.05, 2.85), (3.2, 4.45, 3.15, 2.95), (2.0, 4.75, 3.45, 3.25)]
    rows = rows if level == 0 else [rows[i] for i in ((0, 2, 4, 7) if level == 1 else (0, 2, 7))]
    plain.append(garment(rows, level, sheet.patch('cuirass', 290, 120, chest), on_trunk, (20, 12, 8), power=2.6))
    plain.append(F.neck(min(level + 1, 2), sheet.patch('neck', 60, 40, lambda u, v: tone(F.SKIN, .9 - .2 * v))))

    under = [(2.1, 4.5, 3.2, 3.0), (-.8, 5.0, 3.6, 3.5), (-3.6, 5.35, 3.95, 3.9), (-5.9, 5.6, 4.2, 4.2)]
    plain += wrap(level, sheet, 'skirt', (170, 34, 28), under, 44, (280, 90), columns=(27, 14, 8), folds=9, strips_=True)
    low, high = sheet.patch('strips', 330, 76, strips(20, white, None, 23, 1.2, False, RED)), None
    plain.append(flaps(level, low, [(2.2, 4.62, 3.32, 3.12), (-.6, 5.3, 3.85, 3.75), (-4.3, 5.85, 4.4, 4.35)], 20))
    if level == 0:
        plain.append(flaps(level, low, [(2.25, 4.75, 3.45, 3.25), (.9, 5.2, 3.8, 3.65), (-.9, 5.6, 4.15, 4.05)], 19))
    belt = sheet.patch('belt', 200, 24, leather(12, (92, 54, 34), 0))
    P = around([(3.1, 4.5, 3.2, 3.0), (3., 4.72, 3.42, 3.2), (2.1, 4.92, 3.62, 3.42), (2., 4.7, 3.4, 3.2)] if level < 2 else [(3.1, 4.7, 3.4, 3.2), (2., 4.9, 3.6, 3.4)], pick(level, 16, 12, 8), 2.6)
    plain.append(grid(P, belt, on_trunk(P)))
    plain += mantle(level, sheet)
    F.set_up(man, plain)
    limb = []
    for s in 'lr':
        limb.append(F.arm(man, s, level, sheet.patch('arm', 100, 230, F.arm_paint), lean=1.02))
        limb += F.fist(man, s, level, sheet.patch('fist', 130, 80, F.fist_paint), .5 if s == 'r' else .3)
    spear = [(-26.6, .02), (-25.4, .34), (-24., .42), (-22.4, .55), (-22.3, .5), (0, .5), (14.4, .44), (14.5, .58), (16.8, .46), (18., 1.15, .26), (20.3, .8, .2), (22.8, .03, .02)]
    spear = spear if level == 0 else [spear[i] for i in ((0, 2, 5, 7, 9, 11) if level == 1 else (0, 2, 7, 9, 11))]
    limb += in_frame(man, WEAPON, [shaft(sheet, 'spear', [(0, BRONZE), (.085, (120, 72, 42)), (.832, BRONZE), (.9, (206, 164, 96))], 81, spear, level)])
    bowl_ = [(0, 2.5), (.35, 2.38), (.6, 2.1), (.78, 1.6), (.87, 1.0), (.885, .72), (.99, .66), (1.0, .5)]
    limb += in_frame(man, SHIELD, strapped(level, sheet, 8.8, bowl_, [(0, 2.05), (.6, 1.7), (.84, .8), (.88, .42), (1., .46)], sheet.patch('aspis', 230, 230, aspis_paint),
                                           sheet.patch('hide', 130, 130, hide), shield_up(man), (0, .75, 1.7)))
    return plain + limb


def mantle(level, sheet):
    """The red cloak of the Lakedaimonians: laid round his neck, pinned at the right shoulder, and down his back to the calves."""
    red = (164, 28, 26)
    box = sheet.patch('cloak', 260, 260, cloth(red, 9, 57, 1.1, hem=(.985, .02), trim=(120, 18, 18)))
    n = pick(level, 25, 12, 8)
    round_ = np.radians(np.linspace(-1, 1, n + 1))  # From his left side round his back to his right.
    rows = [(12.6, 3.6, 3.1), (11.2, 5.0, 3.8), (8.5, 5.4, 4.3), (4.5, 5.8, 5.0), (0, 6.5, 6.1), (-4.5, 7.0, 6.9), (-9., 7.2, 7.3), (-13., 7.3, 7.6)]
    rows = rows if level == 0 else [rows[i] for i in ((0, 1, 3, 5, 7) if level == 1 else (0, 2, 4, 7))]
    P, W = [], []
    t = np.linspace(0, 1, n + 1)
    for z, wide, back in rows:
        a = round_ * (112 - 26 * smooth(z, 4, -8)) + np.pi  # Farther back below, where his knees come forward.
        fold = .62 * smooth(z, 12, -9) * (np.cos(2 * np.pi * (6 if n > 12 else 3) * t + .8 * np.sin(5 * t)) if n >= 12 else 0 * t)
        up = 1.5 * smooth(np.abs(t - .5), .3, .5) * smooth(z, 0, -13)
        P.append(np.stack([(wide + fold) * np.sin(a), (back + fold) * np.cos(a) - .1, np.full(n + 1, z) + up], 1) + HIPS)
        k, h = smooth(z, 11.6, 5.), smooth(z, 4.5, -6)
        w = share(n + 1, {'spine_03': 1 - k, CLOAK: k * (1 - h) + 1e-9, HEM: k * h})
        W.append(w)
    P, W = np.array(P), np.array(W)
    vs = np.array([(12.6 - r[0]) / 25.6 for r in rows])
    out = [grid(P, box, W, vs=vs, inside=HIPS + [0, 6., 0] + np.outer([r[0] for r in rows], [0, 0, 1.]))]
    if level < 2:  # Its inside.
        inner = grid(P + (HIPS * [1, 1, 0] + [0, 0, 0] - P * [1, 1, 0]) * .03, box, W, vs=vs, inside=HIPS + [0, 6., 0] + np.outer([r[0] for r in rows], [0, 0, 1.]), inward=True)
        inner.v['n'][:, 3] = 90
        out.append(inner)
    # Its upper edge goes round the throat and over his left shoulder; the right arm stays free.
    m = pick(level, 22, 12, 8)
    b = np.linspace(-np.pi, np.pi, m + 1)
    b[-1] = -np.pi
    left, ahead = np.sin(b), np.cos(b)
    rows = [(13.7, 1.75, 1.75, 1.95, 0), (13.55, 2.6, 2.5, 2.7, .1), (12.75, 3.9, 3.25, 3.3, .5), (11.6, 4.85, 3.6, 3.55, 1.), (10.9, 4.9, 3.5, 3.5, 1.2)]
    rows = rows if level == 0 else rows[::2]
    P = []
    for i, (z, wide, front, back, more) in enumerate(rows):
        drop = more * (1.25 * smooth(left, -.5, .8) - .75 * smooth(left, -.3, -1) + .55 * smooth(ahead, .2, 1))
        ruck = .2 * np.cos(9 * b + 1.5 * i) * (i > 0) if m > 20 else 0 * b
        w = wide * (1 + .16 * smooth(left, .2, .9) * (i > 1) - .1 * smooth(left, -.4, -1) * (i > 1))
        P.append(np.stack([(w + ruck) * left, np.where(ahead > 0, front, back) * ahead + ruck * ahead, z - drop], 1) + HIPS)
    P = np.array(P)
    w = on_trunk(np.minimum(P, HIPS + [99, 99, 11.6]))
    arm = .4 * smooth(P[..., 0] - HIPS[0], 3.6, 5.4)
    w = w * (1 - arm)[..., None]
    w[..., B['upperarm_l']] += arm

    def drape(u, v):
        s = (u - .5) * 2 * np.pi
        n = noise(58, u.shape, (4, 12)) - .5
        lines = np.sin(3.2 * 2 * np.pi * v + 1.6 * np.sin(s + .8) + 5 * n + .8 * s)
        return tone(red, .98 + .28 * smooth(lines, 0, 1) - .36 * smooth(lines, -.2, -1) + .12 * n)

    out.append(grid(P, sheet.patch('drape', 260, 80, drape), w, inside=HIPS + [0, 0, 11.]))
    if level == 0:
        pin = sheet.patch('pin', 20, 20, metal(GOLD, 59, .1, 1.3, .5))
        c = HIPS + np.array([-2.9, 2.75, 12.0])
        way = unit(np.array([-.45, .8, .45]))
        x = across(np.array([0, 0, 1.]), way)
        y = np.cross(way, x)
        out.append(grid(closed([ring(c + way * h, x, y, r, r, 8) for h, r in ((-.2, .75), (.12, .75), (.3, .45))], (False, True)), pin, {'spine_03': 1.}, gloss=140))
    return out


HOPLITE = dict(hip=(-.2, -.3, 22.6), hips=(0, 0, -10), chest=(-3, -1, -14), head=(-6, 0, 8), fl=(4., 2., 0), fr=(-3.9, -1.8, 0), tl=(22, 0), tr=(-38, 0),
               grip=(-9.4, 3.7, 29.6), point=(-.04, -.02, 1), er=(-.75, -.8, -.6), left=(6.6, 7.4, 25.2), face=(.66, .75, .06), rise=(0, 0, 1), el=(.9, -.5, -.7))


def hoplite_clips(man):
    """A long thrust from under the arm to the height of his shoulder, past the edge of the shield as it swings aside. His grip never changes."""
    guard = dict(left=(1.2, 9.4, 28.2), face=(.16, .98, .06), el=(1, -.2, -.5))
    strike = [(0, {}),
              (.11, dict(hip=(-.7, -1.8, 21.8), hips=(-2, 0, -22), chest=(-5, -2, -34), head=(-4, 0, 2), grip=(-10.8, -.8, 29.), point=(.06, .94, .34), left=(4.6, 9., 27.), face=(.36, .93, .06), cloak=(4, 0))),
              (.21, dict(hip=(-1.3, -2.8, 21.), hips=(-3, 0, -28), chest=(-13, -4, -52), fl=(3.8, 3.2, 1.2), head=(-2, 0, 0), grip=(-10.6, -6.8, 27.), point=(.14, 1, -.08), er=(-1, -.5, .1), cloak=(12, 3), hem=(8, 0), **guard)),
              (.35, dict(hip=(.4, 2.4, 21.2), hips=(8, 2, 12), chest=(15, 4, 30), head=(6, 0, 4), fl=(3.7, 5., 0), tl=(12, 0), fr=(-3.7, -1.9, 0), tr=(-42, 26),
                         grip=(-4.4, 14., 30.8), point=(.14, 1, .02), er=(-1, .2, .3), left=(5.4, 6., 27.), face=(.62, .78, .06), el=(1, -.4, -.5), cloak=(-4, -3), hem=(-8, 0))),
              (.54, dict(hip=(.5, 3.2, 20.8), hips=(9, 2, 13), chest=(18, 4, 33), head=(7, 0, 4), fl=(3.7, 5., 0), tl=(12, 0), fr=(-3.7, -1.9, 0), tr=(-42, 28),
                         grip=(-4., 14.2, 30.7), point=(.14, 1, .01), er=(-1, .2, .3), left=(5.6, 5.7, 27.), face=(.66, .75, .06), el=(1, -.4, -.5), cloak=(16, -3), hem=(4, 0))),
              (.72, dict(hip=(-.5, .2, 22.1), hips=(-1, 0, -14), chest=(-4, -2, -26), head=(0, 0, 2), fl=(3.9, 3.3, 1.2), tl=(18, 0), tr=(-39, 4), grip=(-9.2, 1.6, 28.2), point=(.12, 1, .16), er=(-1, -.3, .1),
                         left=(2.2, 9.2, 28.), face=(.2, .97, .06), cloak=(14, 2), hem=(16, 0))),
              (.88, dict(hip=(-.4, -.6, 22.5), chest=(-4, -1, -20), grip=(-9.8, 2.8, 30.), point=(.02, .4, .9), left=(5.2, 8.6, 26.4), face=(.45, .89, .06), cloak=(3, 0), hem=(6, 0))),
              (1, {})]
    slope = dict(grip=(-8.2, 5.4, 30.6), point=(-.12, -.45, .9), er=(-.5, -.6, -1))
    return [('march', man.clip(*march(HOPLITE, slope, 23)), LOOP), ('strike', man.clip(strike, 61, 23), BLOW), ('fall', man.clip(falls(man, HOPLITE, cloak=True, el=(1, -.3, .3)), 40, 23), DROP)]


# --- Open helmets, and what goes with them ---------------------------------------------------


def brim(level, box, edge, out, drop, thick=.16):
    """What stands out from a helmet's hem: `out` and `drop` for each of its corners, with an upper and an under side."""
    way = unit((edge - edge[:-1].mean(0)) * [1, 1, 0])
    tip = edge + way * out[:, None] - np.multiply.outer(drop, [0, 0, 1.])
    root = edge - way * .1
    P = np.array([root + [0, 0, .35], edge + way * .12 + [0, 0, .3], tip, tip - [0, 0, thick], root - [0, 0, .1]])
    if level == 2:
        P = P[[0, 2, 4]]
    return grid(P, box, {'Head': 1.}, vs=np.array([0, .12, .8, .9, 1.])[[0, 2, 4] if level == 2 else slice(None)], inside=np.array([edge[:-1].mean(0)] * len(P)), gloss=130)


def helmet_paint(colour, seed, ribs=False):
    def paint(u, v):
        far = np.abs(u - .5) * 2
        out = metal(colour, seed, .13, 1.22, .34)(u, v)
        out = mix(out, tone(colour, .55), .7 * bump(v, .86, .012))
        out = mix(out, tone(colour, 1.45), .6 * bump(v, .84, .012))
        if ribs:  # The beaten eyebrows over the brow, and the steps down the nape.
            for k in range(3):
                line = .70 - .035 * k - .5 * (far - .02) * (1 - 1.6 * far) + .1 * smooth(far, .2, .3)
                out = mix(out, tone(colour, .6 if k % 2 else 1.45), .7 * bump(v, line, .014) * smooth(far, .34, .28) * smooth(far, .01, .04))
            out = mix(out, tone(colour, 1. + .4 * np.cos(v * 130)), .5 * smooth(far, .74, .82) * smooth(v, .55, .62))
        return out
    return paint


def cheek_paint(colour, seed):
    def paint(u, v):
        out = metal(colour, seed, .14, 1.15, .25)(u, v)
        d = np.maximum(np.abs(u - .5) * 2, np.abs(v - .5) * 2)
        out = mix(out, tone(colour, .5), .8 * bump(d, .8, .035))
        out = mix(out, tone(colour, 1.45), .7 * bump(d, .88, .04))
        return mix(out, tone(colour, 1.35), .5 * bump(np.hypot(u - .5, (v - .45) * .8), 0, .14))
    return paint


def fringe(level, sheet, colour):
    """Short hair that shows under a helmet at the temples and on the nape."""
    n = pick(level, 14, 8, 5)
    a = np.concatenate([np.linspace(q - .55, q + .55, n // 2 + 1) for q in (-1.75, 1.75)]).reshape(2, -1)
    box = sheet.patch('fringe', 60, 40, lambda u, v: F.strands(colour, u, v, 61, (6, 26)))
    return [grid(np.array([skull(q * 2.05, np.full(q.shape, z), grow=g) + CAP for z, g in ((3.2, .1), (2.3, .24), (1.4, .06))]), box, {'Head': 1.}, inside=CAP + [0, 0, 2.3]) for q in a] if level < 2 else []


def baldric(level, box, spots, wide, bones=on_trunk):
    """A strap laid over the trunk: (height over the hips, bearing from ahead towards his left, how far it stands off)."""
    torso = np.array([(2., 4.8, 3.6, 3.4), (5., 4.5, 3.3, 3.1), (8., 4.75, 3.5, 3.2), (10., 4.75, 3.45, 3.2), (11.5, 4.4, 3.0, 3.0), (12.4, 3.6, 2.4, 2.6), (13.2, 2.6, 1.8, 2.)])
    t = np.linspace(0, 1, len(spots))
    k = np.linspace(0, 1, pick(level, 15, 7, 5))
    h, b, off = (np.interp(k, t, [q[i] for q in spots]) for i in range(3))
    w, f, r = (np.interp(h, torso[:, 0], torso[:, i]) for i in (1, 2, 3))
    c, s = np.cos(np.radians(b)), np.sin(np.radians(b))
    g = (np.abs(c) ** 2.4 + np.abs(s) ** 2.4) ** (-1 / 2.4)
    mid = np.stack([(w + off) * s * g, np.where(c > 0, f + off, r + off) * c * g, h], 1) + HIPS
    out = unit((mid - HIPS) * [1, 1, 0] + [0, 0, 1.] * smooth(h, 11.2, 12.8)[:, None] * 3)
    side = unit(np.cross(np.gradient(mid, axis=0), out)) * wide / 2
    P = np.array([mid - side, mid + side])
    return grid(P, box, bones(P), inside=(mid - out * 4).mean(0))


# --- The Phalangite -----------------------------------------------------------------------------


def phalangite(man, level, sheet):
    buff, tan = (214, 186, 136), (164, 118, 68)
    # What his helmet, scarf and belt hide is left out of the farther copies.
    plain = soldier_head(level, sheet, None, spots=[None, ([0, .3, .8, 2.1, 3.9], [3.1, 2.5, 1.9, 1.4, .9, .2, -.45, -1.4]), ([0, .9, 3.9], [3.1, 2.4, 1.4, .5, -.4, -1.4])][level])
    plain += F.legs(level, sheet.patch('leg', 130, 210, F.leg_paint), sheet.patch('foot', 84, 150, sandal((104, 60, 36))), True)
    plain += greaves(level, sheet.patch('greave', 130, 150, greave_paint), True)
    throat = sheet.patch('neck', 60, 40, lambda u, v: tone(F.SKIN, .92 - .2 * v))
    plain += [F.neck(level + 1, throat)] if level < 2 else []
    hem = lambda far: 3.4 - .35 * smooth(far, .08, .26) - .55 * smooth(far, .3, .5) - 1.55 * smooth(far, .52, .78)  # noqa: E731
    brass = sheet.patch('helmet', 230, 120, helmet_paint(BRASS, 51))
    cap, edge = bowl(level, brass, hem, 2.28, 2.85, 2.72, 6.15, 3.0, (22, 12, 8), (8, 5, 3))
    far = np.abs(np.linspace(-1, 1, len(edge)))
    plain += [cap, brim(2 if level else 0, brass, edge, .16 + .4 * smooth(far, .32, .2) + .55 * smooth(far, .7, .9), .06 + .25 * smooth(far, .7, .9))]
    plate = sheet.patch('cheek', 60, 70, cheek_paint(BRASS, 53))
    for side in (-1, 1):
        plain += cheek(level, plate, side, [(3.0, -.9, .9), (2.2, -1.1, 1.25), (1.5, -.95, 1.0), (.8, -.6, 1.6), (.1, -.1, 1.85), (-.45, .5, 1.55)], thick=1)
    plain += fringe(2 if level else 0, sheet, (56, 38, 26))
    ridge = sheet.patch('comb', 40, 160, lambda u, v: tone(BRASS, 1.1 + .4 * np.cos(v * 150) * smooth(u, .2, .4) + .5 * smooth(u, .85, 1) - .4 * bump(u, .18, .06)))
    plain.append(crest(level, ridge, (2.6, 3.0), lambda t: .1 + 1.25 * smooth(t, 0, .35) * smooth(t, 1.02, .7), 28, 205, .22, (.2, 3.05), True))

    def chest(u, v):
        """Layers of linen glued stiff, quilted, laced shut under his left arm, with a bronze band under the breast."""
        n = noise(31, u.shape, (6, 14)) * .5 + noise(32, u.shape, (40, 110)) * .5 - .5
        h, s = 12.9 - 10.9 * v, (u - .5) * 28
        out = tone(buff, 1.04 - .1 * v + .24 * n - .1 * bump(np.abs(s), 7, 1.5))
        out = mix(out, tone(buff, .66), .45 * np.maximum(bump(((h + s) * .55) % 1, .5, .07), bump(((h - s) * .55) % 1, .5, .07)) * smooth(h, 3.6, 3.8) * smooth(h, 8.6, 8.4))
        for q, w, c in ((8.9, .3, tan), (3.35, .3, tan)):
            out = mix(out, tone(c, 1. + .4 * n), smooth(np.abs(h - q), w, w - .06))
            out = mix(out, tone(BRASS, 1.35), smooth(np.hypot((s * .62) % 1 - .5, (h - q) * .75), .2, .14))
        return out

    rows = [(12.7, 2.5, 1.7, 2.1), (12.2, 3.6, 2.2, 2.5), (11.2, 4.35, 2.85, 2.85), (9.6, 4.6, 3.2, 3.0), (7.6, 4.55, 3.2, 2.95), (5., 4.35, 3.05, 2.85), (3.2, 4.45, 3.15, 2.95), (2.0, 4.75, 3.45, 3.25)]
    rows = rows if level == 0 else [rows[i] for i in ((0, 2, 4, 7) if level == 1 else (0, 2, 7))]
    plain.append(garment(rows, level, sheet.patch('cuirass', 290, 120, chest), on_trunk, (22, 14, 8), power=2.6))

    def flap(u, v):
        n, edge = noise(43, u.shape, (6, 20)) - .5, np.minimum(v, 1 - v)
        out = tone(buff, 1.08 + .22 * n)
        out = mix(out, tone(tan, 1. + .3 * n), smooth(np.minimum(edge, (1 - u) * 4), .17, .12))
        d = np.hypot((u - .9) * 5, v - .5)
        return mix(out, tone(BRASS, 1.35 - 1.4 * d), smooth(d, .24, .18))

    for s in (-1, 1) if level < 2 else ():
        plain += yoke(level, sheet.patch('yoke', 200, 60, flap), s, (1.75, 3.95), thick=1)
    under = [(2.1, 4.5, 3.2, 3.0), (-.8, 5.0, 3.6, 3.5), (-3.8, 5.4, 4.0, 3.95), (-6.6, 5.7, 4.3, 4.3)]
    plain += wrap(level, sheet, 'skirt', RED, under, 44, (300, 100), columns=(40, 13, 9), folds=12, strips_=True)
    low = sheet.patch('strips', 330, 90, strips(18, buff, BRASS, 23, .84, True, tan))
    plain.append(flaps(level, low, [(2.2, 4.62, 3.32, 3.12), (-.6, 5.3, 3.85, 3.75), (-4.6, 5.95, 4.5, 4.45)], 18))
    if level == 0:
        plain.append(flaps(level, low, [(2.25, 4.75, 3.45, 3.25), (.9, 5.25, 3.85, 3.7), (-1.3, 5.75, 4.3, 4.2)], 17))
    belt = sheet.patch('belt', 200, 24, leather(12, (104, 60, 36), 22))
    P = around([(3.1, 4.5, 3.2, 3.0), (3., 4.72, 3.42, 3.2), (2.1, 4.92, 3.62, 3.42), (2., 4.7, 3.4, 3.2)] if level == 0 else [(3.1, 4.7, 3.4, 3.2), (2., 4.9, 3.6, 3.4)], pick(level, 18, 12, 8), 2.6)
    plain.append(grid(P, belt, on_trunk(P)))
    red = sheet.patch('scarf', 90, 200, lambda u, v: cloth(RED, 5, 57, 1.)(u, v))
    plain += scarf(level, red, on_trunk, 13.35, 2.75, 2.35, 2.55, .8, 1.5, columns=(18, 10, 6), sides=(7, 4, 3))
    # The shield hangs from this strap too, or he could not spare his left hand for the pike.
    if level < 2:
        plain.append(baldric(level, sheet.patch('strap', 200, 24, leather(27, (96, 54, 32))), [(8.6, 72, .3), (10.4, 40, .3), (11.7, -20, .3), (12.3, -80, .5), (11.9, -140, .4), (10.4, -200, .3), (8.4, -262, .3)], .85))
    F.set_up(man, plain)
    limb = []
    for s in 'lr':
        limb.append(F.arm(man, s, level, sheet.patch('arm', 100, 230, F.arm_paint), start=.2))
        limb += F.fist(man, s, level, sheet.patch('fist', 130, 80, F.fist_paint), .46)
        limb.append(red_sleeve(man, s, level, sheet, -.17))  # Over the cuirass's shoulder.
    pike = [(-21., .03), (-20.6, .34), (-18.4, .5), (-17., .62), (-16.9, .5), (0, .46), (30., .4), (43.4, .34), (43.5, .46), (45., .4), (46., .8, .22), (49., .03, .02)]
    pike = pike if level == 0 else [pike[i] for i in (0, 2, 8, 10, 11)]
    limb += in_frame(man, WEAPON, [shaft(sheet, 'pike', [(0, IRON), (.057, (126, 76, 44)), (.922, IRON), (.96, (190, 194, 200))], 81, pike, level)])
    pelta = [(0, 1.75), (.45, 1.6), (.75, 1.1), (.9, .55), (.97, .42), (1., .22)]
    limb += in_frame(man, SHIELD, strapped(level, sheet, 5.6, pelta, [(0, 1.35), (.7, .75), (.95, .1), (1., .2)] if level == 0 else [(0, 1.35), (.7, .75), (1., .2)], sheet.patch('pelta', 170, 170, pelta_paint), sheet.patch('hide', 110, 110, hide),
                                           shield_up(man), (0, 1.55, .1), cord=False, gloss=120))
    return plain + limb


def pelta_paint(u, v):
    """Beaten bronze with a star in the middle and rings within rings round it, as on the shields of Macedonian soldiers."""
    x, y = (u - .5) * 2, (.5 - v) * 2
    r, a = np.hypot(x, y), np.arctan2(y, x)
    n = noise(33, u.shape, (12, 12)) * .6 + noise(34, u.shape, (40, 40)) * .4 - .5
    out = tone(BRASS, 1.08 + .32 * n - .2 * smooth(r, .4, .9) + .2 * bump(np.hypot(x + .3, y - .35), 0, .3))
    ray = np.abs((a / (2 * np.pi) * 8) % 1 - .5) * 2
    star = smooth(r - .34 * (1 - .75 * (1 - ray)), .02, -.02)
    out = mix(out, tone(BRASS, 1.42), star)
    out = mix(out, tone(BRASS, .5), .8 * bump(r - .34 * (1 - .75 * (1 - ray)), 0, .018))
    t = ((a / (2 * np.pi) * 7) % 1 - .5) * 2 * np.pi / 7
    px, py = r * np.cos(t) - .62, r * np.sin(t)
    for q in (.17, .11, .05):
        out = mix(out, tone(BRASS, .5), .75 * bump(np.hypot(px, py), q, .016))
    out = mix(out, tone(BRASS, .5), .8 * bump(r, .87, .012))
    return mix(out, tone(BRASS, 1.35), .6 * bump(r, .94, .03))


def red_sleeve(man, s, level, sheet, less=0., plates=False):
    rows = [(-.1, 1.4 - less, .4, .8), (.12, 1.72 - less, .6, .4), (.36, 1.95, .9, 0.), (.64, 2.1, 1.15, 0.), (.62, 1.85, 1.05, 0.), (.4, 1.6, .5, 0.)]
    if plates:  # It goes with the shoulder plates over it, each held partly by the chest.
        rows = [(t, g, low, chest) for (t, g, low, _), chest in zip(rows, (.92, .7, .42, .2, .2, .42))]
    rows = rows if level == 0 else [rows[i] for i in ((0, 1, 3, 5) if level == 1 else (0, 1, 3))]
    return sleeve(man, s, level, sheet.patch('sleeve', 160, 70, cloth(RED, 7, 47, .9, hem=(.955, .03), trim=CRIMSON)), rows, (12, 8, 6), 5, .06)


PHALANGITE = dict(hip=(-.2, -.6, 22.0), hips=(2, 0, -30), chest=(3, 0, -44), head=(-2, 0, -4), fl=(3.9, 3.4, 0), fr=(-3.9, -2.9, 0), tl=(4, 0), tr=(-62, 0),
                  grip=(-6.4, -1.6, 21.6), point=(.12, .56, .83), er=(-1, -.8, -.2), left=(8, 4, 24), face=(.55, .83, .05), el=(1, .7, -.35))


def phalangite_clips(man):
    """The pike comes down level, is drawn back to the hip, and goes in with both arms and the weight of his body."""
    strike = [(0, {}),
              (.1, dict(hip=(-.4, -1.6, 21.8), hips=(0, 0, -36), chest=(1, -2, -52), grip=(-7.6, -4., 21.8), point=(.16, .9, .42))),
              (.22, dict(hip=(-.7, -2.4, 21.4), hips=(-3, 0, -42), chest=(-4, -4, -58), head=(0, 0, -2), grip=(-7.8, -6.6, 22.4), point=(.17, 1, .03), face=(.45, .89, .05))),
              (.35, dict(hip=(.5, 2.4, 20.6), hips=(9, 1, -16), chest=(17, 2, -24), head=(6, 0, 0), fl=(3.7, 6.2, 0), tl=(2, 0), tr=(-60, 20), grip=(-6., 3.4, 23.4), point=(.12, 1, .04), face=(.7, .7, .05))),
              (.44, dict(hip=(.6, 2.7, 20.5), hips=(10, 1, -14), chest=(19, 2, -21), head=(7, 0, 0), fl=(3.7, 6.2, 0), tl=(2, 0), tr=(-60, 22), grip=(-5.8, 3.9, 23.4), point=(.12, 1, .03), face=(.72, .68, .05))),
              (.62, dict(hip=(-.4, -.6, 21.5), hips=(0, 0, -34), chest=(2, -1, -48), head=(1, 0, -2), fl=(3.8, 4.2, 0), tl=(3, 0), grip=(-7.6, -4.4, 22.2), point=(.16, 1, .12), face=(.5, .86, .05))),
              (.8, dict(hip=(-.3, -.9, 21.9), chest=(2, 0, -47), grip=(-7.2, -2.8, 21.8), point=(.15, .82, .56))),
              (1, {})]
    walk = dict(hips=(0, 0, -16), chest=(-1, 0, -34), grip=(-7.8, .4, 22.8), point=(.14, .34, .94))
    fall = falls(man, PHALANGITE, spear=(-13., -2., 3.4), el=(1, -.3, .3))
    return [('march', man.clip(*march(PHALANGITE, walk)), LOOP), ('strike', man.clip(strike, 61, 21), BLOW), ('fall', man.clip(fall, 40, 21), DROP)]


# --- The Legionary ------------------------------------------------------------------------------


LAPS = [8.7 - 1.12 * i for i in range(7)]  # Where the hoops round his body begin, from the breast down.


def hoops(u, v):
    """Iron plates that lap over one another downwards, with bronze ties down the front and hinges on the breast."""
    h, s = 12.9 - 10.9 * v, (u - .5) * 28
    n = noise(31, u.shape, (10, 20)) * .5 + noise(32, u.shape, (36, 60)) * .3 + noise(36, u.shape, (90, 14)) * .2 - .5
    t = ((LAPS[0] - h) / 1.12) % 1
    low = h < LAPS[0]
    out = tone(STEEL, 1.02 + .42 * n + np.where(low, .22 * smooth(t, .25, .85) - .5 * bump(t, .02, .12) - .5 * bump(t, 1., .03), .12 * bump(h, 10.6, .8)))
    out = mix(out, tone(STEEL, .35), .8 * bump(h, LAPS[0], .1))
    out = mix(out, tone((58, 44, 36), 1.), .85 * bump(s, 0, .07) * (h < 11.6))
    for x in (-1, 1):  # A loop and tie on each hoop, and buckles on the breast plates.
        tie = np.maximum(np.abs(s - .62 * x) / .42, np.abs(t - .52) / .26)
        out = mix(out, tone(BRASS, 1.2 - .3 * t), smooth(tie, 1.05, .85) * low)
        out = mix(out, tone(BRASS, .4), .8 * bump(tie, 1.05, .14) * low)
        for q, w, k in ((11.2, .55, 2.6), (9.6, .3, .7)):
            tie = np.maximum(np.abs(s - k * x) / .5, np.abs(h - q) / w)
            out = mix(out, tone(BRASS, 1.2), smooth(tie, 1.05, .85))
            out = mix(out, tone(BRASS, .4), .8 * bump(tie, 1.05, .14))
    out = mix(out, tone((90, 52, 32), 1.), smooth(np.abs(s), .4, .3) * smooth(np.abs(t - .52), .1, .06) * low)
    dot = np.hypot((s * .5) % 1 - .5, (t - .8) * .56)
    return mix(out, tone(BRASS, 1.3), smooth(dot, .1, .06) * low * smooth(np.abs(s), 1.6, 1.8))


def shoulder(man, s, level, sheet):
    """Five plates over the shoulder. Each lies on the next, and the farther out it is the more it goes with the arm."""
    def paint(u, v):
        n = noise(37, u.shape, (12, 18)) - .5
        out = tone(STEEL, 1.05 + .3 * n + .25 * smooth(v, .3, .85) - .45 * bump(v, 0, .1) - .5 * bump(v, 1, .04))
        d = np.hypot((u * 7) % 1 - .5, (v - .72) * 1.1)
        return mix(out, tone(BRASS, 1.3 - .8 * d), smooth(d, .15, .1))
    box = sheet.patch('plate', 170, 46, paint)
    S, E, W, hinge, fold = bent(man, s)
    way = unit(E - S)
    chest = man.rest[B['spine_03']][:3, :3]
    out = chest @ [(1 if s == 'l' else -1) * .95, 0, -.3]
    plates = [(-.44, -.2, 1.5, 1.8, 2.5, 2.8, 0), (-.25, .0, 1.5, 2.03, 2.45, 2.76, .1), (-.04, .2, 1.72, 2.23, 2.35, 2.66, .32), (.16, .38, 1.9, 2.32, 2.25, 2.54, .6), (.34, .56, 1.98, 2.36, 2.15, 2.44, .8)]
    if level:
        # Fewer plates, each as long as those it stands for.
        plates = [(plates[i][0], plates[j][1], plates[i][2], plates[j][3], plates[i][4], *plates[j][5:]) for i, j in (((0, 1), (2, 3), (4, 4)) if level == 1 else ((0, 2), (3, 4)))]
    made, turn = [], np.radians(np.linspace(-108, 108, pick(level, 11, 7, 5)))
    for a, b, up0, up1, side0, side1, arm in plates:
        P = []
        for t, up, side in ((a, up0, side0), (b, up1, side1), (b + .01, up1 - .22, side1 - .22)):
            bend = smooth(t, -.15, .4)
            axis = unit(out * (1 - bend) + way * bend)
            top = across(unit(chest[:, 2] * (1 - .6 * bend) - across(fold, way) * .6 * bend * (1 if W[2] > E[2] - 3 else 1)), axis)
            x = np.cross(top, axis)
            q = S + (way if t > 0 else out) * F.UPPER * t
            P.append(q + np.multiply.outer(np.cos(turn) * up, top) + np.multiply.outer(np.sin(turn) * side, x))
        P = np.array(P if level == 0 else P[:2])
        made.append(grid(P, box, {'spine_03': 1 - arm, f'upperarm_{s}': arm} if arm else {'spine_03': 1.}, vs=np.array([0, .97, 1.])[:len(P)], inside=np.repeat(S[None] + out * a, len(P), 0) - chest[:, 2] * .5, gloss=120))
    return made


def scutum_paint(u, v):
    """Red, with wings and thunderbolts in yellow round the boss, and a bronze edge."""
    size = 4 * u.shape[1], 4 * u.shape[0]
    im = Image.new('L', size, 0)
    d = ImageDraw.Draw(im)
    at = lambda q: tuple((np.array(q) * [1, -1] * .5 + .5) * size)  # noqa: E731
    for x in (-1, 1):
        for y in (-1, 1):
            for k in range(6):  # A wing: feathers one above another, the longest nearest the middle, each bent up at its end.
                low, far = .035 + .062 * k, .84 - .085 * k
                line = [np.array([.17 + (far - .17) * t, low + .30 * (1 - .06 * k) * t ** 2.2]) for t in np.linspace(0, 1, 9)]
                wide = [.029, .031, .032, .033, .033, .031, .027, .02, .004]
                d.polygon([at(q * [x, y] + [0, w * y]) for q, w in zip(line, wide)] + [at(q * [x, y] - [0, w * y]) for q, w in zip(line[::-1], wide[::-1])], fill=255)
    for y in (-1, 1):
        bolt = [(-.035, .16), (.035, .16), (.035, .76), (.10, .76), (0, .92), (-.10, .76), (-.035, .76)]
        d.polygon([at((a, b * y)) for a, b in bolt], fill=255)
        for x in (-1, 1):
            zig = [(.16, .46), (.36, .62), (.29, .645), (.50, .78), (.44, .80), (.68, .925), (.33, .775), (.40, .75), (.19, .605), (.26, .58)]
            d.polygon([at((a * x, b * y)) for a, b in zig], fill=255)
    m = np.asarray(im.resize(u.shape[::-1], Image.LANCZOS)) / 255.
    x, y = (u - .5) * 2, (v - .5) * 2
    n = noise(33, u.shape, (16, 10)) * .6 + noise(34, u.shape, (60, 40)) * .4 - .5
    out = tone((172, 30, 26), 1.04 + .3 * n - .12 * v - .25 * smooth(np.abs(x), .6, 1))
    out = mix(out, tone((60, 16, 14), 1.), .5 * np.clip(np.roll(m, 1, 0) - m, 0, 1))
    out = mix(out, tone((232, 176, 62), 1.02 + .34 * n), m * np.clip(.95 + .3 * n, 0, 1))
    edge = np.maximum(np.abs(x) - .93, (np.abs(y) - .96) * 1.8)
    out = mix(out, tone(BRASS, 1.15 + .3 * n), smooth(edge, -.005, .01))
    out = mix(out, tone((60, 20, 16), 1.), .7 * bump(edge, -.012, .012))
    plate = np.maximum(np.abs(x) / .2, np.abs(y) / .125)
    out = mix(out, tone(BRASS, .95 + .3 * n), smooth(plate, 1.02, .97))
    return mix(out, tone((60, 20, 16), 1.), .6 * bump(plate, 1.03, .05))


def scutum(level, sheet, high=23., radius=7.4, half=62):
    """Glued strips of wood, bent to nearly half a drum. His hand holds a bar across the hole that the boss covers."""
    n, one = pick(level, 14, 8, 5), {SHIELD: 1.}
    a, z = np.radians(np.linspace(half, -half, n + 1)), np.linspace(high / 2, -high / 2, 3 if level < 2 else 2)
    place = lambda r, z_: np.array([np.stack([r * np.sin(a), 2.1 - radius + r * np.cos(a), np.full(n + 1, q)], 1) for q in z_])  # noqa: E731
    red = sheet.patch('scutum', 230, 330, scutum_paint)
    out = [grid(place(radius, z), red, one, inside=[0, -9., 0]),
           grid(place(radius - .35, z), sheet.patch('behind', 90, 120, planks_flat(75)), one, inside=[0, -9., 0], inward=True)]
    if level < 2:  # The bronze edge.
        f, b = place(radius + .1, (z[0] + .1, z[-1] - .1)), place(radius - .45, (z[0] + .1, z[-1] - .1))
        loop = [np.concatenate([q[0], q[1, ::-1], q[0, :1]]) for q in (f, b)]
        edge = sheet.patch('edge', 60, 16, metal(BRASS, 74, .14, 1.25, .5))
        out.append(grid(np.array(loop), edge, one, inside=[0, 2.1 - radius * .3, 0], gloss=100))
    rows = [(1.95, 2.05), (1.8, 2.3), (1.4, 2.45), (1.3, 2.9), (.95, 3.5), (.45, 3.85)] if level == 0 else [(1.7, 2.0), (1.35, 2.7), (.7, 3.7)]
    m = pick(level, 14, 8, 5)
    rings = [ring(np.array([0, y, 0]), np.array([1., 0, 0]), np.array([0, 0, 1.]), r, r, m) for r, y in rows]
    out.append(grid(closed(rings, (False, True)), sheet.patch('boss', 60, 40, metal(STEEL, 73, .14, 1.4, .7)), one, vs=np.linspace(1, 0, len(rings) + 1), inside=[0, 1., 0], gloss=120))
    if level < 2:
        bar = sheet.patch('bar', 24, 60, leather(29, (120, 78, 44)))
        out.append(tube([[-4.3, .05, 0], [-2.6, 0, 0], [0, 0, 0], [2.6, 0, 0], [4.3, .05, 0]], .42, 5, bar, one))
    return out


def planks_flat(seed):
    def paint(u, v):
        k = np.floor(u * 9)
        n = noise(seed, u.shape, (6, 70)) - .5
        out = tone((132, 86, 50), .95 + .1 * np.sin(k * 2.7) + .4 * n - .4 * smooth(np.abs(u * 9 - k - .5), .43, .5))
        for q in (.12, .5, .88):
            out = mix(out, tone((104, 66, 38), 1. + .4 * n), smooth(np.abs(v - q), .035, .028))
        return out
    return paint


def legionary(man, level, sheet):
    plain = soldier_head(level, sheet, None)
    plain += F.legs(level, sheet.patch('leg', 130, 210, F.leg_paint), sheet.patch('foot', 84, 150, sandal((96, 56, 34))))
    plain.append(F.neck(min(level + 1, 2), sheet.patch('neck', 60, 40, lambda u, v: tone(F.SKIN, .92 - .2 * v))))
    hem = lambda far: 3.4 - .3 * smooth(far, .08, .26) - .25 * smooth(far, .3, .4) + .2 * bump(far, .47, .07) - 2.1 * smooth(far, .54, .74)  # noqa: E731
    brass = sheet.patch('helmet', 260, 130, helmet_paint(BRASS, 51, True))
    cap, edge = bowl(level, brass, hem, 2.3, 2.85, 2.75, 5.95, 3.1, (24, 14, 8), (8, 5, 3), lambda far, t: .1 * smooth(far, .6, .9) * t ** 3)
    far = np.abs(np.linspace(-1, 1, len(edge)))
    ledge = sheet.patch('brim', 200, 40, lambda u, v: tone(BRASS, 1.12 + .3 * np.cos(v * 26) * smooth(np.abs(u - .5), .33, .38) + .25 * (noise(52, u.shape, (6, 20)) - .5) + .3 * bump(v, .78, .05) - .5 * smooth(v, .86, .95)))
    plain += [cap, brim(level, ledge, edge, .14 + .8 * smooth(far, .3, .2) + .3 * bump(far, .47, .06) + 1.95 * smooth(far, .68, .86), .05 - .1 * smooth(far, .3, .2) + .6 * smooth(far, .68, .86))]
    plate = sheet.patch('cheek', 60, 70, cheek_paint(BRASS, 53))
    for side in (-1, 1):
        plain += cheek(level, plate, side, [(3.0, -.7, 1.0), (2.2, -1.0, 1.3), (1.5, -.95, 1.05), (.8, -.7, 1.7), (.1, -.2, 1.95), (-.45, .5, 1.6)])
    if level == 0:  # The tie under his chin, and the crest holder on top.
        plain.append(tube([CAP + q for q in ([-1.7, 1.6, -.3], [-.8, 2.45, -.62], [0, 2.7, -.68], [.8, 2.45, -.62], [1.7, 1.6, -.3])], .16, 4, sheet.patch('tie', 20, 30, leather(28, (96, 54, 32))), {'Head': 1.}))
        plain.append(tube([CAP + [0, .2, 5.7], CAP + [0, .2, 6.35]], [.5, .3], 6, brass, {'Head': 1.}, gloss=120))
    # Body armour: breast plates, then six hoops, each standing out over the next at its lower edge.
    body = np.array([(2., 4.75, 3.42, 3.22), (5., 4.45, 3.15, 2.95), (8.7, 4.65, 3.3, 3.05), (9.8, 4.65, 3.25, 3.05), (11.2, 4.4, 2.9, 2.9), (12.2, 3.6, 2.25, 2.55), (12.7, 2.5, 1.75, 2.15)])
    size = lambda h, more=0.: tuple(np.interp(h, body[:, 0], body[:, i]) + more for i in (1, 2, 3))  # noqa: E731
    rows = [(h, *size(h)) for h in (12.7, 12.2, 11.2, 9.8)] + [(LAPS[0], *size(LAPS[0], .24))]
    for a, b in zip(LAPS, LAPS[1:]):
        rows += [(a - .01, *size(a, .0)), (b, *size(b, .24 if b > 2 else .1))]
    rows = rows if level == 0 else [rows[i] for i in ((0, 2, 4, 5, 8, 11, 14, 16) if level == 1 else (0, 2, 4, 16))]
    vs = (12.9 - np.array([r[0] for r in rows])) / 10.9
    plain.append(garment(rows, level, sheet.patch('hoops', 300, 170, hoops), on_trunk, (20, 12, 8), power=2.6, vs=vs, gloss=120))
    under = [(2.2, 4.6, 3.3, 3.1), (-.8, 5.1, 3.7, 3.6), (-3.8, 5.5, 4.1, 4.05), (-6.6, 5.75, 4.4, 4.4)]
    plain += wrap(level, sheet, 'skirt', RED, under, 44, (320, 130), columns=(44, 18, 10), folds=13)
    belt = sheet.patch('belt', 200, 28, leather(12, (92, 52, 32), 20))
    P = around([(2.9, 4.7, 3.35, 3.15), (2.8, 4.95, 3.62, 3.4), (1.7, 5.1, 3.78, 3.55), (1.6, 4.8, 3.5, 3.3)] if level < 2 else [(2.9, 4.9, 3.6, 3.4), (1.6, 5.05, 3.75, 3.5)], pick(level, 18, 12, 8), 2.6)
    plain.append(grid(P, belt, on_trunk(P)))
    apron = sheet.patch('apron', 60, 130, studded)  # Studded straps before his lap.
    if level < 2:
        for k in range(4) if level == 0 else (.5, 2.5):
            x = (k - 1.5) * (.98 if level == 0 else .98)
            w = .4 if level == 0 else .85
            P = np.array([[HIPS + [x * g + j * w, y - .05 * x * x, z] for j in (-1, 1)] for z, y, g in ((1.7, 3.85, 1), (-.8, 4.15, 1.04), (-3.4, 4.5, 1.08), (-4.6, 4.62, 1.1))])
            plain.append(grid(P, apron, hanging(P), inside=HIPS + [0, 0, -1.]))
    cream = sheet.patch('scarf', 90, 200, cloth((214, 190, 146), 5, 57, 1.))
    plain += scarf(level, cream, on_trunk, 13.3, 2.6, 2.3, 2.5, .72, 1.6, [(.1, 2.75, 12.0, .3), (.55, 3.35, 10.9, .55), (.75, 3.5, 9.9, .7)])
    # The sword hangs high on his right, where a man with a long shield can draw it.
    hang = {'pelvis': .75, 'thigh_r': .25}
    top, tip = HIPS + [-5.75, .5, 2.4], HIPS + [-6.5, -.5, -7.4]
    along = lambda t: top + (tip - top) * t  # noqa: E731
    sheath = sheet.patch('sheath', 40, 120, sheath_paint)
    rows = [(0, .85, .34), (.02, .92, .4), (.82, .9, .36), (.96, .3, .22), (1., .24, .2)] if level == 0 else [(0, .9, .38), (.82, .9, .36), (1., .2, .2)]
    plain.append(tube([along(t) for t, _, _ in rows], [(b, c) for _, b, c in rows], pick(level, 6, 4, 4), sheath, hang, gloss=60, look=[1., 0, .1], power=2.6))
    if level < 2:
        hilt = sheet.patch('hilt', 30, 60, hilt_paint)
        rows = [(-.02, .5), (-.05, .85), (-.10, .8), (-.12, .36), (-.2, .4), (-.29, .34), (-.31, .62), (-.36, .72), (-.41, .5)] if level == 0 else [(-.02, .8), (-.12, .4), (-.29, .36), (-.36, .7)]
        plain.append(tube([along(t) for t, _ in rows], [r for _, r in rows], pick(level, 7, 5), hilt, hang))
    F.set_up(man, plain)
    limb = []
    for s in 'lr':
        limb.append(F.arm(man, s, level, sheet.patch('arm', 100, 230, F.arm_paint), start=.42))
        limb += F.fist(man, s, level, sheet.patch('fist', 130, 80, F.fist_paint), .6 if s == 'r' else .42)
        limb.append(red_sleeve(man, s, level, sheet, .16, True))
        limb += shoulder(man, s, level, sheet)
    pilum = [(-24.6, .04), (-23.4, .34), (-23.3, .5), (-20., .58), (0, .6), (6.4, .62), (6.5, .95), (9.2, .85), (10., .3), (10.1, .24), (21.4, .2), (21.6, .46), (24., .03)]
    pilum = pilum if level == 0 else [pilum[i] for i in (0, 2, 4, 6, 7, 9, 12)]
    limb += in_frame(man, WEAPON, [shaft(sheet, 'pilum', [(0, IRON), (.026, (176, 116, 58)), (.638, (150, 94, 48)), (.71, (112, 114, 120))], 81, pilum, level)])
    limb += in_frame(man, SHIELD, scutum(level, sheet))
    return plain + limb


def studded(u, v):
    n = noise(24, u.shape, (12, 8)) - .5
    out = tone((112, 62, 36), 1. + .3 * n - .5 * smooth(np.abs(u - .5), .4, .5))
    d = np.hypot((u - .5) * 1.1, (v * 7) % 1 - .5)
    out = mix(out, tone(BRASS, 1.4 - 1.5 * d), smooth(d, .33, .25) * (v < .86))
    return mix(out, tone(BRASS, 1.2 - .4 * np.abs(u - .5)), smooth(v, .865, .885))


def sheath_paint(u, v):
    n = noise(25, u.shape, (20, 6)) - .5
    out = tone((74, 44, 30), 1.05 + .4 * n)
    for q, w in ((.03, .035), (.2, .02), (.34, .02), (.9, .1)):
        out = mix(out, tone(BRASS, 1.12 + .3 * n), smooth(np.abs(v - q), w, w - .008))
        out = mix(out, tone(BRASS, .45), .7 * bump(np.abs(v - q), w, .006))
    return out


def hilt_paint(u, v):
    out = tone((206, 180, 136), 1. + .25 * np.cos(v * 90) * smooth(np.abs(v - .5), .24, .2))
    return mix(out, tone((150, 96, 52), 1.05), smooth(np.abs(v - .5), .25, .27))


LEGIONARY = dict(hip=(-.2, -.2, 22.8), hips=(0, 0, -8), chest=(-3, -1, -10), head=(-3, 0, 6), fl=(3.7, 1.5, 0), fr=(-3.6, -1.3, 0), tl=(20, 0), tr=(-30, 0),
                 grip=(-9.6, 3.6, 27.6), point=(-.035, -.02, 1), er=(-.75, -.75, -.7), left=(8.4, 5.4, 20.8), face=(.5, .86, 0), el=(1, -.7, -.4))


def legionary_clips(man):
    """The shield is punched out and up before him, then the pilum goes in past its edge with hip and shoulder behind it. He does not let go
    of it: a pilum that flew would have to be back in his hand before the next blow."""
    strike = [(0, {}),
              (.1, dict(hip=(-.7, -1.1, 22.6), hips=(-2, 0, -20), chest=(-5, -2, -30), head=(-3, 0, 2), grip=(-10., .4, 28.4), point=(.04, .6, .8), left=(6.4, 7.6, 22.), face=(.3, .95, .03))),
              (.22, dict(hip=(-1.2, -2.1, 22.0), hips=(-4, 0, -30), chest=(-9, -4, -46), head=(-2, 0, 0), grip=(-9.6, -4.6, 26.4), point=(.14, 1, .03), er=(-1, -.5, .1), left=(3.6, 10.4, 24.), face=(.1, .99, .1), el=(1, -.4, -.5))),
              (.35, dict(hip=(.4, 2.3, 21.4), hips=(8, 2, 10), chest=(17, 4, 28), head=(5, 0, 4), fl=(3.5, 4.8, 0), tl=(12, 0), fr=(-3.5, -1.5, 0), tr=(-36, 26),
                         grip=(-4.4, 11.8, 27.2), point=(.16, 1, .04), er=(-1, .2, .3), left=(9.4, 4.4, 21.6), face=(.62, .78, .04))),
              (.44, dict(hip=(.5, 2.6, 21.3), hips=(9, 2, 11), chest=(20, 4, 31), head=(6, 0, 4), fl=(3.5, 4.8, 0), tl=(12, 0), fr=(-3.5, -1.5, 0), tr=(-36, 28),
                         grip=(-4., 12.2, 27.2), point=(.16, 1, .05), er=(-1, .2, .3), left=(9.6, 4., 21.4), face=(.66, .75, .04))),
              (.61, dict(hip=(-.5, .1, 22.2), hips=(-1, 0, -12), chest=(-3, -2, -24), head=(0, 0, 2), fl=(3.6, 2.6, 0), tl=(18, 0), tr=(-33, 4), grip=(-9.2, 1.4, 26.8), point=(.12, 1, .16), er=(-1, -.3, .1),
                         left=(5.4, 8.4, 22.8), face=(.2, .98, .05))),
              (.8, dict(hip=(-.4, -.5, 22.7), chest=(-4, -1, -17), grip=(-10., 2.6, 28.), point=(.02, .4, .9), left=(7.4, 6.6, 21.6), face=(.36, .93, .02))),
              (1, {})]
    walk = dict(grip=(-8.4, 5., 30.4), point=(-.12, -.35, .93), er=(-.5, -.6, -1), left=(8., 6., 22.))
    return [('march', man.clip(*march(LEGIONARY, walk)), LOOP), ('strike', man.clip(strike, 61, 21), BLOW), ('fall', man.clip(falls(man, LEGIONARY), 40, 21), DROP)]


# --- The Barbarian Spearman ---------------------------------------------------------------------


PELT = (98, 72, 50)


def fur(seed, rows, across_, colour=PELT):
    """A pelt with the hair outside: locks that lie over one another, each dark at its root and lighter at its tip."""
    def paint(u, v):
        n, broad = noise(seed, u.shape, (rows, across_)), noise(seed + 1, u.shape, (4, 7)) - .5
        t = (v * rows * .8 + 2.6 * noise(seed + 2, u.shape, (4, across_)) + 1.5 * noise(seed + 4, u.shape, (7, across_ * 2))) % 1
        hair = noise(seed + 3, u.shape, (rows * 2, across_ * 4))
        light = .62 + .42 * smooth(t, .0, .8) * smooth(t, 1., .9) + .5 * (n - .5) + .6 * (hair - .5) + .4 * broad
        return mix(tone(colour, light), tone((158, 128, 92), light), .5 * smooth(t, .55, 1) * smooth(n, .4, .7))
    return paint


def ragged(n, seed, deep, level):
    """An uneven edge of locks: how far each column hangs lower."""
    q = np.random.default_rng(seed).random(n + 1) * .6 + .4 * (np.arange(n + 1) % 2)
    q[-1] = q[0]
    return deep * q * (level < 2)


def raider(man, level, sheet):
    dark = (58, 38, 26)
    plain = [F.head(level, sheet.patch('face', 200, 170, F.face(.12, dark)), 1.35,
                    spots=[None, ([0, .3, .8, 2.1, 3.9], [4.9, 3.7, 3., 2.5, 1.9, 1.4, .9, .2, -.6]), ([0, .9, 3.9], [4.9, 3.1, 2.4, 1.4, .5, -.4])][level])]  # Hood and collar hide the rest.
    pelt, wool, hide_ = sheet.patch('pelt', 330, 260, fur(61, 15, 34)), (96, 82, 66), (92, 58, 36)
    # A hood of the same pelt, drawn up over long hair.
    n = pick(level, 24, 12, 8)
    a = np.linspace(-np.pi, np.pi, n + 1)
    far = np.abs(a) / np.pi  # 0 ahead.
    edge = 4.35 - .4 * smooth(far, .1, .2) - 4.2 * smooth(far, .2, .33) - .9 * smooth(far, .5, .8)
    steps, P = np.linspace(0, 1, pick(level, 8, 4, 4)), []
    for i, t in enumerate(steps):
        z = 5.64 + (edge - 5.64) * t ** 1.15
        g = .55 + .22 * np.sin(np.pi * t) - .1 * (t == 1) + (.12 * (np.arange(n + 1) % 2) - .06) * (level == 0 and 0 < t < 1)
        P.append(skull(a * 2.05, z, grow=g) + CAP + [0, 0, .3 * (1 - t) ** 2])
    P[-1] = P[-1] - np.multiply.outer(ragged(n, 5, .45, level), [0, 0, 1.])
    P.append(skull(a * 2.05, edge + .05, grow=.12) + CAP)  # Its thickness, seen from ahead.
    plain.append(grid(closed(P, (True, False)), pelt, {'Head': 1.}, us=np.linspace(0, .55, n + 1), vs=np.r_[.02, .04 + steps * .4, .42], inside=CAP + [0, .1, 2.6]))

    def trousers(u, v):
        n_ = noise(16, u.shape, (12, 7)) - .5
        check = np.sin(v * 60) * .06 + np.sin(u * 2 * np.pi * 12) * .05
        return tone(wool, 1. + .4 * n_ + check + .1 * smooth(-np.cos(2 * np.pi * u), 0, 1) - .3 * bump((v * 5 + 2 * n_) % 1, .5, .12) * smooth(v, .1, .3) - .3 * smooth(v, .12, 0))

    def boot(u, v):
        """Soft shoes of one hide, drawn together over the foot with a thong."""
        y, x, n_ = v * 5.7 - 1.35, np.abs(u - .5) * 2, noise(23, u.shape, (10, 8)) - .5
        out = tone(hide_, 1. + .35 * n_ - .25 * smooth(x, .5, 1) + .15 * bump(x, .3, .2) * smooth(y, 1, 3))
        out = mix(out, tone(hide_, .45), .85 * bump(x, .1 + .09 * np.abs(np.sin(y * 4)), .035) * smooth(y, 3.4, 3.1) * smooth(y, .3, .6))
        return np.where((v > .975)[..., None], tone((58, 38, 26), 1.), out)

    legs = F.legs(level, sheet.patch('leg', 110, 170, trousers), sheet.patch('foot', 84, 150, boot), boots=True)
    plain += legs
    shaft_ = sheet.patch('shaft', 110, 110, boot_paint(hide_))
    m = pick(level, 11, 7, 5)
    for s, x in (('l', 1), ('r', -1)):
        rows = [(-11.4, 1.72, 1.6, 2.05), (-13.4, 1.6, 1.42, 1.98), (-15.2, 1.24, 1.28, 1.45), (-17., 1.1, 1.15, 1.25), (-18.7, 1.16, 1.25, 1.35)]
        cuff = [(-10.7, 1.5, 1.4, 1.8), (-10.6, 1.95, 1.85, 2.25), (-11.4, 2.15, 2.05, 2.5), (-12.3, 1.95, 1.9, 2.3)]
        for part, box, up in ((rows if level == 0 else rows[::2], shaft_, 0), (cuff if level == 0 else [cuff[0], cuff[2], cuff[3]] if level == 1 else [cuff[1], cuff[3]], pelt, 1)):
            P = []
            for i, (z, wide, front, back) in enumerate(part):
                q = HIPS + [F.HIP * x, 0, z]
                r = ring(q, np.array([1., 0, 0]), np.array([0, 1., 0]), wide, 1., m, start=180)
                d = (r - q)[:, 1]
                r[:, 1] = q[1] + np.where(d > 0, d * front, d * back)
                if up and i == len(part) - 1:
                    r[:, 2] -= ragged(m, 7, .7, level)
                P.append(r)
            P, z = np.array(P), np.array([r[0] for r in part])
            foot = smooth(z, -17.2, -18.6)
            w = np.repeat(share(len(z), {f'calf_{s}': 1 - foot, f'foot_{s}': foot + 1e-9}), m + 1, 0)
            plain.append(grid(P, box, w, us=np.linspace(0, .5, m + 1) if up else None, vs=np.linspace(.5, .72, len(z)) if up else (-11.4 - z) / 7.3, inside=P[:, :-1].mean(1)))
    linen = (196, 178, 146)

    def shirt(u, v):
        out = cloth(linen, 9, 42, .6)(u, v)
        s_ = (u - .5) * 28
        for q in (.24, .36, .5):
            out = mix(out, tone(linen, .58), .3 * bump(v - q - .014 * s_ ** 2 * (1 - q), 0, .025) * smooth(np.abs(s_), 5, 2))
        return mix(out, tone(linen, .5), .45 * smooth(noise(48, u.shape, (7, 9)), .62, .85))

    rows = [(12.9, 2.4, 1.6, 2.2), (12.1, 4.4, 2.35, 2.6), (11.1, 5.2, 2.75, 2.85), (9.2, 5.0, 3.15, 3.05), (6.4, 4.65, 3.2, 3.), (3.9, 4.85, 3.55, 3.35), (2.7, 4.0, 2.9, 2.75)]
    rows = rows if level == 0 else [rows[i] for i in ((0, 2, 4, 6) if level == 1 else (1, 3, 6))]
    plain.append(garment(rows, level, sheet.patch('shirt', 220, 120, shirt), on_trunk, (18, 12, 8)))
    skirt = [(2.9, 4.05, 2.95, 2.8), (.9, 4.9, 3.6, 3.5), (-1.7, 5.4, 4.0, 4.0), (-4.6, 5.8, 4.4, 4.4)]
    hem = sheet.patch('skirt', 280, 100, cloth(linen, 11, 44, 1.1, hem=(.9, .05), trim=(126, 40, 30)))
    c = pick(level, 40, 16, 9)
    part = skirt if level == 0 else [skirt[0], skirt[2], skirt[3]] if level == 1 else [skirt[0], skirt[3]]
    made = garment(part, level, hem, hanging, (40, 16, 9), 11, .24)
    plain.append(made)
    lined(plain, skirt, level, hem, (20, 10, 8), 1.5)
    belt = sheet.patch('belt', 200, 28, leather(12, (84, 50, 32), 0))
    P = around([(3.4, 4.3, 3.15, 3.), (3.3, 4.6, 3.45, 3.3), (2.1, 4.7, 3.55, 3.4), (1.95, 4.35, 3.2, 3.05)] if level == 0 else [(3.4, 4.55, 3.4, 3.2), (2., 4.65, 3.5, 3.3)], pick(level, 18, 11, 8))
    plain.append(grid(P, belt, on_trunk(P)))
    if level < 2:  # A plain bronze ring for a buckle, and the end of the belt pulled through it.
        t = np.linspace(0, 2 * np.pi, pick(level, 9, 6))
        spots = np.array([HIPS + [.9 * np.sin(q), 3.62 - .1 * np.abs(np.sin(q)), 2.7 + .8 * np.cos(q)] for q in t])
        plain.append(tube(spots, .17, pick(level, 4, 3), sheet.patch('ring', 30, 20, metal(BRONZE, 73)), {'pelvis': .5, 'spine_01': .5}, ends=(False, False), look=[0, 1., 0], gloss=90))
        way = [HIPS + q for q in ([-.4, 3.6, 2.7], [-1.1, 4.0, 1.4], [-1.3, 4.4, -1.8])]
        plain.append(tube(way, [(.42, .14), (.4, .13), (.34, .1)], 4, belt, {'pelvis': .8, 'thigh_r': .2}, look=[0, 1., 0], power=4, start=45))
    plain += pelts(level, sheet, pelt)
    F.set_up(man, plain)
    limb = []

    def forearm(u, v):
        """Bare, with a hide guard laced round the wrist."""
        t, n_ = v * 2.08, noise(18, u.shape, (14, 10)) - .5
        out = F.arm_paint(u, v)
        on = smooth(np.abs(t - 1.64), .3, .285)
        lace = np.abs(((t * 7 + 1.2 * np.abs((u * 2) % 1 - .5)) % 1) - .5)
        guard = tone(hide_, 1. + .4 * n_ - .35 * bump(np.abs(t - 1.64), .28, .03))
        return mix(out, mix(guard, tone((168, 126, 82), 1.), smooth(lace, .1, .05) * .8), on)

    for s in 'lr':
        limb.append(F.arm(man, s, level, sheet.patch('arm', 100, 230, forearm), start=.42, lean=1.06))
        limb += F.fist(man, s, level, sheet.patch('fist', 130, 80, F.fist_paint), .5)
        rows = [(-.1, 1.6, .6, .7), (.12, 1.95, .8, .4), (.38, 2.08, 1.1, .05), (.62, 2.2, 1.35, 0.), (.6, 1.95, 1.2, 0.), (.4, 1.6, .5, 0.)]
        rows = rows if level == 0 else [rows[i] for i in ((0, 2, 3, 5) if level == 1 else (0, 1, 3))]
        limb.append(sleeve(man, s, level, sheet.patch('sleeve', 150, 70, cloth(linen, 7, 47, .9, hem=(.93, .05), trim=(126, 40, 30))), rows, (13, 8, 6), 5, .06))
    spear = [(-20.4, .3), (-20.2, .5), (0, .54), (13., .48), (13.1, .62), (15.4, .5), (16.4, 1.2, .26), (18.6, .85, .2), (21.4, .03, .02)]
    spear = spear if level == 0 else [spear[i] for i in (1, 4, 6, 8)]
    limb += in_frame(man, WEAPON, [shaft(sheet, 'spear', [(0, (150, 104, 58)), (.80, (112, 114, 118)), (.88, (150, 152, 156))], 81, spear, level)])
    limb += in_frame(man, SHIELD, round_shield(level, sheet, 7., 1.5, raider_boards, (112, 114, 118), (190, 270), True))
    return plain + limb


def boot_paint(colour):
    def paint(u, v):
        n = noise(26, u.shape, (12, 9)) - .5
        out = tone(colour, 1.02 + .4 * n + .15 * bump(v, .25, .2) - .3 * bump((v * 3.2 + .6 * n) % 1, .5, .1) * smooth(v, .35, .6))
        for k in (-1, 1):  # A thong wound crosswise.
            d = np.abs(((v * 4 + k * u * 2) % 1) - .5)
            out = mix(out, tone(colour, .4), .6 * smooth(d, .12, .07))
            out = mix(out, tone((150, 108, 68), 1. + .3 * n), smooth(d, .07, .045))
        return out
    return paint


def raider_boards(u, v):
    """Limewood boards, a stripe of ochre red laid on by hand, and raw hide stitched over the edge."""
    x, y = (u - .5) * 2, (v - .5) * 2
    r, k = np.hypot(x, y), np.floor((x + 1) * 3.5)
    grain, n = noise(71, u.shape, (6, 90)), noise(72, u.shape, (14, 10)) - .5
    out = tone((176, 146, 104), .98 + .09 * np.sin(k * 2.7) + .36 * (grain - .5) + .2 * n - .5 * smooth(np.abs((x + 1) * 3.5 - k - .5), .45, .5))
    line = x * .86 + y * .62 + .035 * np.sin(9 * y) + .05 * n
    out = mix(out, tone((150, 40, 30), 1. + .3 * n), smooth(np.abs(line), .105, .085) * np.clip(.72 + .9 * (grain - .3), .4, .95))
    for q, w in ((-.46, .35), (.58, -.3), (.2, .75)):  # Cuts and cracks from old fights.
        out = mix(out, tone((60, 42, 28), 1.), .8 * bump(x + .3 * (y - w), q, .012) * smooth(np.abs(y - w), .22, .1))
    out = mix(out, tone((112, 78, 50), 1.05 + .4 * n), smooth(r, .885, .9))
    stitch = np.abs((np.arctan2(y, x) / (2 * np.pi) * 40) % 1 - .5)
    return mix(out, tone((214, 190, 146), 1.), smooth(stitch, .12, .07) * smooth(np.abs(r - .9), .06, .045))


def pelts(level, sheet, box):
    """A collar of long fur round his shoulders, pinned at the throat, and the rest of the hide down his back."""
    n = pick(level, 25, 13, 8)
    out, P, W = [], [], []
    round_, t = np.radians(np.linspace(-1, 1, n + 1)), np.linspace(0, 1, n + 1)
    rows = [(12., 4.6, 3.6), (9., 5.5, 4.5), (4.5, 5.9, 5.1), (0, 6.4, 5.9), (-4.5, 6.8, 6.6), (-9.2, 7.0, 7.2)]
    rows = rows if level == 0 else [rows[i] for i in ((0, 1, 3, 5) if level == 1 else (0, 2, 5))]
    for z, wide, back in rows:
        a = round_ * (108 - 22 * smooth(z, 4, -8)) + np.pi
        fold = .5 * smooth(z, 12, -9) * (np.cos(2 * np.pi * 4 * t + np.sin(5 * t)) if n > 12 else 0 * t)
        low = 1.3 * smooth(np.abs(t - .5), .3, .5) * smooth(z, 0, -9) - ragged(n, 9, 1.1, level) * (z < -9)
        P.append(np.stack([(wide + fold) * np.sin(a), (back + fold) * np.cos(a) - .1, z + low], 1) + HIPS)
        k, h = smooth(z, 11.6, 5.), smooth(z, 4.5, -6)
        W.append(share(n + 1, {'spine_03': 1 - k, CLOAK: k * (1 - h) + 1e-9, HEM: k * h}))
    P, W = np.array(P), np.array(W)
    mid = HIPS + [0, 6., 0] + np.outer([r[0] for r in rows], [0, 0, 1.])
    out.append(grid(P, box, W, vs=np.linspace(.05, 1, len(rows)), inside=mid))
    if level < 2:  # The skin side.
        k = min(level, 1)  # The collar hides the top of it.
        inner = grid((P + (HIPS - P) * [.035, .035, 0])[k:], sheet.patch('skinside', 60, 60, lambda u, v: tone((150, 116, 82), .9 + .4 * (noise(66, u.shape, (6, 6)) - .5))), W[k:], inside=mid[k:], inward=True)
        out.append(inner)
    m = pick(level, 28, 15, 9)
    b = np.linspace(-np.pi, np.pi, m + 1)
    b[-1] = -np.pi
    c, s = np.cos(b), np.sin(b)
    rows = [(13.9, 1.8, 1.7, 2.1), (14.2, 2.7, 2.4, 2.9), (13.3, 4.2, 3.4, 3.7), (11.9, 5.5, 4.0, 4.2), (10.2, 5.95, 4.15, 4.6), (9.9, 5.4, 3.7, 4.2)]
    rows = rows if level == 0 else [rows[i] for i in ((0, 1, 3, 4) if level == 1 else (1, 3, 4))]
    P = []
    for i, (z, wide, front, back) in enumerate(rows):
        tuft = (.22 * (np.arange(m + 1) % 2) if 0 < i < len(rows) - 1 and level == 0 else 0 * b)
        cut = 1.3 * bump(s, 0, .32) * (c > 0) * (z < 11)  # It parts a little under the pin.
        low = ragged(m, 11, 1., level) * (i >= len(rows) - (2 if level == 0 else 1))
        P.append(np.stack([(wide + tuft) * s, np.where(c > 0, front, back) * c + tuft * c, z - low + cut], 1) + HIPS)
    P = np.array(P)
    w = on_trunk(np.minimum(P, HIPS + [99, 99, 11.6]))
    side = P[..., 0] - HIPS[0]
    arm = .42 * smooth(np.abs(side), 3.4, 5.6)
    w = w * (1 - arm)[..., None]
    w[..., B['upperarm_l']] += arm * (side > 0)
    w[..., B['upperarm_r']] += arm * (side < 0)
    out.append(grid(P, box, w, us=np.linspace(0, 1, m + 1), vs=np.linspace(0, .5, len(rows)), inside=HIPS + [0, 0, 11.]))
    if level == 0:  # The pin: a bronze bow brooch.
        pin = sheet.patch('ring', 30, 20)
        out.append(tube([HIPS + q for q in ([-.9, 3.75, 11.9], [-.4, 4.45, 12.0], [.4, 4.5, 11.9], [1., 3.85, 11.7])], [.16, .34, .3, .12], 6, pin, {'spine_03': 1.}, gloss=130))
    return out


RAIDER = dict(hip=(.1, -.3, 21.7), hips=(3, 0, -14), chest=(7, 0, -24), head=(-3, 0, 6), fl=(4.3, 3.3, 0), fr=(-4.3, -2.7, 0), tl=(12, 0), tr=(-46, 0),
              grip=(-9.4, -.8, 22.4), point=(.16, .95, -.27), er=(-1, -.5, .1), left=(7.4, 6.6, 24.6), face=(.38, .92, .05), rise=(.05, 0, 1), el=(.9, -.5, -.6))


def raider_clips(man):
    """He knocks the other's guard aside with the shield, and drives the spear up from below with a long step."""
    strike = [(0, {}),
              (.12, dict(hip=(-.7, -1.9, 20.5), hips=(1, 0, -22), chest=(3, -2, -40), grip=(-10.6, -4.4, 21.6), point=(.18, .96, -.31), left=(5.8, 9., 26.), face=(.16, .98, .08), cloak=(4, 0))),
              (.21, dict(hip=(-1., -2.6, 19.8), hips=(2, 0, -26), chest=(-3, -4, -56), fl=(4.1, 4.4, 1.5), head=(0, 0, 2), grip=(-10.4, -7.4, 21.2), point=(.2, .98, -.22), left=(4.2, 10.4, 27.), face=(-.02, .99, .1), cloak=(9, 3), hem=(8, 0))),
              (.35, dict(hip=(.7, 2.8, 20.3), hips=(11, 2, 12), chest=(23, 3, 30), head=(4, 0, 6), fl=(4., 6.4, 0), tl=(8, 0), fr=(-4., -2.8, 0), tr=(-50, 26), grip=(-4.6, 14.8, 27.6), point=(.18, .98, .16),
                         left=(12., 4., 25.6), face=(.8, .6, .06), el=(.5, -1, -.5), cloak=(4, -3), hem=(-4, 0))),
              (.52, dict(hip=(.8, 3.5, 20.5), hips=(12, 2, 13), chest=(25, 3, 33), head=(4, 0, 6), fl=(4., 6.4, 0), tl=(8, 0), fr=(-4., -2.8, 0), tr=(-50, 28), grip=(-4.2, 15., 29.4), point=(.16, .98, .26),
                         left=(12.2, 3.6, 25.4), face=(.82, .57, .06), el=(.5, -1, -.5), cloak=(18, -3), hem=(6, 0))),
              (.73, dict(hip=(-.2, .2, 21.4), hips=(3, 0, -14), chest=(8, -1, -26), fl=(4.2, 4.6, 1.3), tl=(11, 0), tr=(-47, 5), grip=(-9.8, -.6, 24.2), point=(.2, .98, -.04), left=(7.2, 7.4, 25.6), face=(.34, .94, .06), cloak=(16, 2), hem=(16, 0))),
              (.88, dict(hip=(0, -.5, 21.6), chest=(7, 0, -28), grip=(-9.6, -.4, 23.4), point=(.18, .96, -.22), cloak=(3, 0), hem=(6, 0))),
              (1, {})]
    # Keep the low carry close to his guard. A charge can cut from any row of the walk straight to the wind-up.
    walk = dict(chest=(9, 0, -14), hips=(4, 0, -8), grip=(-9.8, .2, 23.6), point=(.16, .96, -.19), er=(-1, -.5, .1), left=(8., 5.6, 24.4))
    return [('march', man.clip(*march(RAIDER, walk, 23, sway=1.25)), LOOP), ('strike', man.clip(strike, 61, 23), BLOW), ('fall', man.clip(falls(man, RAIDER, cloak=True), 40, 23), DROP)]


# --- Clips that all of them share ---------------------------------------------------------


LOOP, BLOW, DROP = {'loop': True, 'seconds': .8, 'stride': 22.5}, {'hit': .35, 'seconds': 1.}, {'seconds': .7}


def march(stance, more, bones=21, count=48, sway=1.):
    """A step with each leg. The renderer keeps the foot that bears weight where it stands, and gives the other its lift
    (`march::prepare`), so each leg is drawn lifted while it is its turn: up behind him first, then swung ahead."""
    base = stance | more
    keys = []
    for i in range(13):
        t = i / 12
        turn, bob = np.sin(2 * np.pi * (t - .06)), np.cos(4 * np.pi * (t - .31))
        k = dict(more)
        for s, start in (('l', .0625), ('r', .5625)):
            q = ((t - start) % 1) / .5  # 0 to 1 while it is this leg's turn.
            x, y, _ = base['f' + s]
            yaw, _ = base['t' + s]
            if q < 1:
                k['f' + s] = (x, y - 2.2 + 5.2 * q, 3.4 * np.sin(np.pi * min(q * 1.1 + .05, 1)))
                k['t' + s] = (yaw * .7, 38 - 62 * q)
            else:
                k['f' + s], k['t' + s] = (x, y - 2.2 + 5.2 * (q > 2.5), 1.2), (yaw * .7, 38 if q < 2.5 else -20)
        x, y, z = base['hip']
        k['hip'] = (x - .45 * turn * sway, y + .3, z - .1 + .28 * bob)
        a, b, c = base['chest']
        k['chest'] = (a + 5, b + 1.4 * turn, c - 5.5 * turn * sway)
        a, b, c = base['hips']
        k['hips'] = (a + 2, b - 1.6 * turn, c + 4 * turn * sway)
        g, l = np.array(base['grip']), np.array(base['left'])
        k['grip'] = tuple(g + [0, 1.1 * turn * sway, .35 * bob])
        k['left'] = tuple(l + [0, -.8 * turn * sway, .3 * bob])
        p = np.array(base['point'], float)
        k['point'] = tuple(p + [0, .05 * turn, 0])
        k['cloak'] = (13 + 4 * bob, 2.5 * np.sin(2 * np.pi * (t - .2)))
        k['hem'] = (9 + 7 * np.cos(4 * np.pi * (t - .4)), 3 * np.sin(2 * np.pi * (t - .3)))
        keys.append((t, k))
    return keys, count, bones, True


# How the renderer moves him (`march::Gait`): one step to a hex, his right foot first, as it stands behind. Each foot passes back under him while it bears
# weight, and the other swings past it, so they lead in turn. Two hexes are one round, which begins and ends near his stance.
STEPS = {'cycles': .5, 'passes': True, 'feet': [{'bones': [12], 'lift': .5625, 'swing': .5}, {'bones': [18], 'lift': .0625, 'swing': .5}]}
HEEL, TOE = 1.5, 1.9  # How far his sole reaches behind his ankle, and ahead of the ball of his foot.
# Shares of the library's walk: his reach, as wide as the stone has room for, the height of a swinging foot, and the sway and turn of his hips.
REACH, LIFT, SWAY, TURN = .56, .22, 1.5, 2.4


def stride(stance, more, bones=21, count=32):
    """That walk on his own stance, with his hands on spear and shield. His shield and head keep still."""
    base, keys, leg = stance | more, [], F.THIGH + F.SHIN
    feet, hips = walked(count)
    middle = (base['fl'][1] + base['fr'][1]) / 2
    for i in range(count + 1):
        t, j, k = i / count, (i - count // 16) % count, dict(more)
        for s, foot in zip('lr', STEPS['feet']):
            y, z, up = feet[s][j]
            q = (t - foot['lift']) % 1 / foot['swing']
            most = 18 + 30 * smooth(q, .12, .4) if q < 1 else 18  # A sandal doesn't hang straight down, and one that turns far shrinks as he sets off or stops.
            up = most * np.tanh(up / most)
            a = np.radians(up)
            under = TOE * np.sin(a) if a > 0 else -(F.BALL + HEEL) * np.sin(a)
            over = leg * LIFT * max(z - .125, 0) * np.sin(np.pi * q) ** .7 if q < 1 else 0  # The library's ankle is .125 up when it stands.
            k['f' + s] = (base['f' + s][0] * .85, middle + .36 + leg * REACH * y, under + over)
            k['t' + s] = (base['t' + s][0] * .45, up)
        x, _, z, tip, yaw = hips[j]
        x, z, yaw = leg * x, leg * z - .25, yaw * TURN
        k['hip'] = (base['hip'][0] * .3 + x * SWAY, middle + .1, base['hip'][2] + z)
        k['hips'], k['chest'], k['head'] = (0, tip * 1.6, base['hips'][2] * .3 + yaw), (4, 0, base['chest'][2] * .7 - yaw * .9), (2, 0, 2)
        k['grip'] = tuple(np.array(base['grip']) + [x * .8, .6 + .22 * yaw, z])
        k['left'] = tuple(np.array(base['left']) + [x * .8, .4, z])
        keys.append((t, k))
    return keys, count, bones, True


def falls(man, stance, spear=(-13., -5., 3.4), cloak=False, el=(1, -.3, -1)):
    """Struck: his chest is thrown back and round, a knee gives way, he goes down on his seat and then his back. The weapon
    comes down level at his right side, clear of his legs, and leaves his hand."""
    g, l = np.array(stance['grip'], float), np.array(stance['left'], float)
    fl, fr = np.array(stance['fl'], float), np.array(stance['fr'], float)
    yaw = stance['chest'][2]
    p = np.array(stance['point'], float)
    drop = dict(lies=spear, lay=(.1, 1, .02))
    keys = [(0, {}),
            (.13, dict(hip=(-.4, -1.3, 22.2), hips=(8, -3, -6), chest=(-20, -7, yaw - 24), head=(14, 0, yaw - 8), grip=(-10.6, g[1] - 1.2, g[2] + .8), left=tuple(l + [1.2, -1.6, 2.6]), point=tuple(p * .55 + np.array([.09, 1, .1]) * .45))),
            (.34, dict(hip=(-.6, -3.4, 16.4), hips=(-12, -4, -10), chest=(-26, -9, yaw - 20), head=(-14, -4, yaw - 4), fl=tuple(fl + [.4, 1., 0]), tr=(stance['tr'][0], 30), fr=tuple(fr + [0, .6, 0]),
                       grip=(-11.4, g[1] - 2.4, g[2] - 2.4), left=tuple(l + [2.4, -2.4, 1.6]), point=(.09, 1, .12), er=(-1, -.2, -.6), free=.1, **drop)),
            (.58, dict(hip=(-.8, -4.6, 7.2), hips=(-44, -4, -12), chest=(-58, -8, -14), head=(-34, -6, -4), fl=(4., 5.2, .3), fr=(-3.8, 4.4, .2), tl=(24, -26), tr=(-26, -12),
                       grip=(-10.6, -7.4, 13.), point=(.1, 1, .02), left=(9.4, -7., 15.5), face=(.3, .75, .6), rise=(.2, -.5, .8), er=(-1, -.2, -.4), el=(1, -.4, -.2), free=.7, **drop)),
            (.74, dict(hip=(-.8, -3.2, 5.3), hips=(-82, -3, -12), chest=(-97, -6, -14), head=(-76, -8, -4), fl=(4.4, 7.4, .5), fr=(-3.6, 5.2, 0), tl=(30, -46), tr=(-24, -4),
                       grip=(-10.4, -13.6, 2.6), point=(.1, 1, .02), left=(8.8, -11.2, 5.6), face=(.1, .16, 1), rise=(.3, -.9, .1), er=(-1, 0, .1), el=el, free=1, **drop)),
            (.83, dict(hip=(-.8, -3.2, 5.6), hips=(-80, -3, -12), chest=(-92, -5, -14), head=(-88, -10, -4), fl=(4.4, 7.4, .4), fr=(-3.6, 5.4, 0), tl=(30, -48), tr=(-24, -4),
                       grip=(-10.6, -13.8, 3.2), point=(.1, 1, .02), left=(9., -11.2, 6.2), face=(.12, .22, 1), rise=(.3, -.9, .1), er=(-1, 0, .1), el=el, free=1, **drop)),
            (1, dict(hip=(-.8, -3.2, 5.2), hips=(-84, -3, -12), chest=(-99, -6, -14), head=(-96, -16, -4), fl=(4.6, 7.6, .5), fr=(-3.6, 5.4, 0), tl=(34, -52), tr=(-26, -4),
                     grip=(-10.8, -13.8, 2.), point=(.1, 1, .02), left=(9., -11., 5.2), face=(.1, .14, 1), rise=(.3, -.9, .1), er=(-1, 0, .1), el=el, free=1, **drop))]
    if cloak:  # It lies under him, not in the stone.
        for (_, k), a, b in zip(keys[1:], (4, 8, 14, 24, 24, 24), (2, 4, 6, 8, 8, 8)):
            k |= dict(cloak=(a, 0), hem=(b, 0))
    return keys


#        dress, stance, how his left hand is held, clips, bones, how far he is turned at rest
UNITS = {'foot': (levy, LEVY, dict(holds='boss'), levy_clips, 21, -.35),
         'spartan-hoplite': (hoplite, HOPLITE, dict(holds='strap'), hoplite_clips, 23, 0.),
         'phalangite': (phalangite, PHALANGITE, dict(holds='both', reach=11.5), phalangite_clips, 21, -.3),
         'legionary': (legionary, LEGIONARY, dict(holds='boss'), legionary_clips, 21, 0.),
         'barbarian-spearman': (raider, RAIDER, dict(holds='boss'), raider_clips, 23, -.4)}


def build(name, folder):
    dress, stance, hands, clips, bones, turn = UNITS[name]
    man, sheet = F.Man(stance, **hands), F.Sheet()
    stones, base = F.stone(sheet)
    levels = [dress(man, k, sheet) for k in range(3)]
    still = lambda m: not (m.w[:, [WEAPON, SHIELD]].sum() > len(m.v) * .5)  # noqa: E731
    blocks = [m for m in levels[0] if still(m)] + [stones[0]]
    for made in levels:
        F.sky(made, blocks)
    if bones > F.CLOAK:
        man.wear(levels[0])
    levels = [[s, *m] for s, m in zip(stones, levels)]
    files = F.write(name, folder, man, sheet, levels, base, clips(man), turn, bones, gait=STEPS if name == 'foot' else None)
    listed, poses, *mesh = steps.read(folder)
    steps.solve(name, listed, poses, *mesh)
    listed['sha256']['poses.f32'] = hashlib.sha256(poses.tobytes()).hexdigest()
    (folder / 'poses.f32').write_bytes(poses.tobytes())
    (folder / 'manifest.json').write_text(json.dumps(listed, sort_keys=True) + '\n')
    if name in throwers.MEN:  # He stands at ease.
        throwers.written(folder, name)
    if name == 'phalangite':  # He grounds his pike.
        from rests import guns
        guns.write(folder, name)
    return {k: (folder / k).read_bytes() for k in files}


def main():
    a = argparse.ArgumentParser()
    a.add_argument('units', nargs='*', default=[])
    a.add_argument('--out', type=Path, default=ROOT / 'assets/tabletop')
    a.add_argument('--check', action='store_true')
    a = a.parse_args()
    for name in a.units or UNITS:
        folder = a.out / f'unit-{name}'
        if a.check:
            with tempfile.TemporaryDirectory() as t:
                if any((folder / k).read_bytes() != d for k, d in build(name, Path(t)).items()):
                    raise SystemExit(f'{name}: the pack is not what this script makes')
            continue
        folder.mkdir(parents=True, exist_ok=True)
        build(name, folder)


if __name__ == '__main__':
    main()
