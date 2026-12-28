"""The Grand Canyon on the tabletop."""
import numpy as np
from PIL import Image, ImageDraw
from wonder_kit import (HIGH, PAINT, ROCK, SHEET, distance, edge, field, finish, grove, joined, line, mixed, noise,
                        off, on_rock, ribbon, rgb, sampled, shrunk, side_of, smooth, texture)

# Where the picture of its layers lies on the sheet: left, top, width, height.
LAYERS = 0, 1712, 1024, 200
# The canyon wall from the rim down: this share of its depth, then how far out from the rim. Cliffs, and ledges between.
STEPS = np.array([(0, 0), (.17, .15), (.22, 1.7), (.47, 2.0), (.53, 4.1), (.72, 4.4), (.80, 6.3), (1, 8.4)])
# The layers' colours from the rim down, each to this share of the depth: cream, red, buff, deep red, grey, dark.
BEDS = [(.17, (232, 202, 156)), (.22, (206, 158, 108)), (.47, (190, 88, 52)), (.53, (214, 160, 114)),
        (.72, (158, 74, 50)), (.80, (196, 146, 108)), (1, (134, 90, 74))]


def layers():
    w, h = LAYERS[2:]
    y = np.arange(h)[:, None] / (h - 1.)
    bend = .014 * noise((h, w), 60, 1) + .010 * noise((h, w), 9, 2) + .006 * noise((h, w), 2.5, 8)
    at = np.clip(y + bend, 0, 1)
    ends = np.array([b[0] for b in BEDS])
    k = np.searchsorted(ends, at).clip(0, len(BEDS) - 1)
    c = np.array([b[1] for b in BEDS])[k] / 255.
    # Dust from above lies on what is below it, in streaks.
    streaks = np.clip(.5 + .5 * noise((h, w), 6, 9, (2.4, .3)), 0, 1)
    c = mixed(c, np.roll(c, 14, 0) * (y > .08)[..., None] + c * (y <= .08)[..., None], .55 * streaks)
    # Thin beds within each layer, and cracks down through the cliffs.
    thin = np.interp(at.ravel() * 46, np.arange(48), np.random.default_rng(3).uniform(-1, 1, 48)).reshape(h, w)
    cracks = smooth(1.1, 2.1, noise((h, w), 4, 5, (2.6, .22)))
    low = np.r_[0, ends][k]
    under = smooth(.018, 0, at - low) * (k > 0)
    c = c * (1 + .08 * thin + .07 * noise((h, w), 2, 6, (1, 1.6)) + .10 * noise((h, w), 26, 7) - .30 * cracks - .20 * under)[..., None]
    return c


def scarp(path, at, side, top, foot, spread, seed, brow=3.6, jag=1., low=(0, 1), hem=None):
    """One side of the canyon, from a strip of the land behind its rim down to the floor in ledges."""
    out, n = off(path, side), len(path)
    luck = np.random.default_rng(seed)
    top, foot = (np.broadcast_to(np.asarray(v, float), n) for v in (top, foot))
    # Buttresses stand out from it, less the lower they are.
    wander = np.zeros(n)
    k = 0
    while k < n:
        long = max(int(luck.uniform(2.2, 5.5) / max(at[1], .1)), 2)
        wander[k:k + long] = luck.uniform(-1, 1)
        k += long
    wander = np.convolve(np.pad(wander, 1, 'edge'), [.25, .5, .25], 'valid') * jag
    spread = np.broadcast_to(np.asarray(spread, float), n)
    share, far = STEPS.T
    reach = far[None] * spread[:, None] + wander[:, None] * (1 - .55 * share)[None] * smooth(-.1, .1, share)[None]
    reach[:, 0] = reach[:, 1] - .25
    reach += luck.uniform(-.13, .13, reach.shape)
    high = top[:, None] + (foot - top)[:, None] * share[None]
    high[:, 1:-1] += luck.uniform(-.16, .16, (n, len(share) - 2))
    parts, turn = [], np.floor(at * ROCK / (LAYERS[2] - 1)).astype(int)
    for t in np.unique(turn):
        i = np.flatnonzero(turn == t)
        i = np.arange(i[0], min(i[-1] + 2, n))
        u = np.minimum(at[i] - t * (LAYERS[2] - 1) / ROCK, (LAYERS[2] - 2) / ROCK)
        uv = on_rock(LAYERS, u[:, None] + 0 * share[None], np.broadcast_to(low[0] + (low[1] - low[0]) * share, (len(i), len(share))), 1e3)
        parts.append(ribbon(path[i], out[i], reach[i], high[i], uv))
    if np.any(brow):
        rim = np.zeros((n, 2 if hem is None else 3, 2)) + [(LAYERS[0] + 4) / SHEET[0], (LAYERS[1] + 4) / SHEET[1]]
        back = np.broadcast_to(-np.asarray(brow, float), n)
        far, up = np.c_[back, reach[:, 0]], np.c_[top + .06, top + .02]
        if hem is not None:
            # Its hem dips under the board's ground behind the rim, so that it ends without an edge.
            far, up = np.c_[back - hem[0], far], np.c_[np.minimum(hem[2], top) - .45, np.minimum(hem[1], top) + .1, up[:, 1]]
        parts.append(ribbon(path, out, far, up, rim, (0, 0, 255, 0)))
    return joined(parts)


def butte(x, y, wide, long, turn, top, foot, seed, spread=.55):
    """A flat-topped tower that the river left standing, in the same layers as the walls."""
    a = np.linspace(0, 2 * np.pi, 37)
    luck = np.random.default_rng(seed)
    r = 1 + sum(f * np.sin(k * a + luck.uniform(0, 6.28)) for k, f in ((2, .10), (3, .18), (5, .13), (8, .07)))
    c, s = np.cos(turn), np.sin(turn)
    p = np.c_[wide * r * np.cos(a), long * r * np.sin(a)] @ np.array([[c, s], [-s, c]]) + [x, y]
    p[-1] = p[0]
    at = np.r_[0, np.hypot(*np.diff(p, axis=0).T).cumsum()] + 13 * seed
    side = -side_of(p, (x, y))
    m = scarp(p, at, side, top, foot, spread, seed, brow=0, jag=.25)
    # Its flat top, in the pale stone of the rim.
    flat = np.r_[p[:-1] + off(p, side)[:-1] * .3, [[x, y]]]
    n = len(p) - 1
    uv = (flat - [x, y]) * ROCK / SHEET + [(LAYERS[0] + 300) / SHEET[0], (LAYERS[1] + 14) / SHEET[1]]
    uv[:, 1] = uv[:, 1].clip((LAYERS[1] + 3) / SHEET[1], (LAYERS[1] + 24) / SHEET[1])
    tris = np.array([(k, (k + 1) % n, n) for k in range(n)])
    pos = np.c_[flat, np.full(n + 1, top + .05)]
    look = np.tile([0., 0, 1], (n + 1, 1))
    from wonder_kit import wound
    return joined([m, wound(dict(pos=pos, normal=look, uv=uv, extra=np.zeros((n + 1, 4), int), tris=tris))])


def canyon(pack):
    """A desert plateau cut open from side to side. Layered cliffs go down to a broad bench with flat-topped towers on it, and
    a river winds through a gorge of its own in the bench."""
    x, y = field()
    small, mid, big = (noise(x.shape, s, 40 + k) for k, s in enumerate((4, 14, 46)))
    RIM, BENCH, FLOOR = 3.2, -6.2, -10.4
    north, n_at = line([(-26.6, -11.6), (-23.6, -12.6), (-19.4, -8.6), (-14.4, -4.6), (-11.8, -.9), (-9.8, -1.3), (-7.8, -4.8), (-4, -5.5), (-.6, -4.3),
                        (1.6, -4.7), (3.6, -1.6), (5.2, 1.3), (8.2, 1.7), (10.4, -.2), (11.8, -3.4), (14.4, -4.6), (16, -2.7), (17.4, -2.5), (19, -4.5), (22, -3.6), (25, 1), (26.8, 8.6)], .45)
    south, s_at = line([(-26.6, -11.2), (-25.2, -5.6), (-22, 1.6), (-18.5, 7), (-16, 11), (-12.5, 14.5), (-9.4, 13), (-7.4, 12.6), (-5.5, 16), (-3, 20),
                        (2, 21.2), (7, 21.8), (10, 20.5), (12, 16.8), (14, 16), (16.5, 19), (20, 18.8), (23.8, 15.4), (26.8, 9.4)], .45)
    river, r_at = line([(-26.4, -11.4), (-21.6, -6), (-16.8, 0), (-12, 4.5), (-7, 3.6), (-2.6, 6.4), (-1.6, 11.4), (2.4, 14.9), (7.4, 13.4), (9.4, 8.6),
                        (13.6, 5.6), (18.6, 7.2), (22.6, 10), (26.6, 9)], .5)
    sketch = Image.new('L', (PAINT * 2,) * 2)
    ImageDraw.Draw(sketch).polygon([tuple((p + 36) / 72 * PAINT * 2) for p in np.r_[north, south[::-1]]], fill=255)
    cut = np.asarray(sketch.resize((PAINT, PAINT), Image.BOX)) / 255.
    out, from_river = edge(x, y), distance(x, y, river)
    rim_far = distance(x, y, np.r_[north, south])
    ends = lambda px: smooth(26.7, 20, abs(px))
    # The gorge closes with the canyon at both its ends.
    HALF = 3.9
    half = lambda px: .15 + (HALF - .15) * smooth(26.6, 19, abs(px))
    # The far plateau rises toward the rim, but not where the roads and the bridge meet it.
    rise = smooth(.98, .28, out) * smooth(-12, 2, x) * smooth(6, -1, y)
    high = RIM * rise + .14 * mid + .05 * small
    # The bench falls away from the foot of the cliffs toward the gorge.
    fall = smooth(0, 7, rim_far) * 1.5
    bench = (BENCH + .9 - fall + .22 * mid + .10 * small) * ends(x)
    at_brink = lambda p, o: sampled(bench, p, o, .5)
    deep = lambda px: FLOOR * ends(px)
    bed = deep(x) - .5
    inner = np.where(from_river < half(x), bed, bench)
    inner = np.where(shrunk(np.where(from_river < half(x), -1., 0.), 11) < 0, shrunk(inner, 11), inner)
    ground = np.where(cut > .02, np.minimum(high, inner), high)
    ground = np.where((shrunk(-cut, 11) < -.02) & (cut <= .02), np.minimum(shrunk(ground, 11), BENCH * ends(x)), ground)
    # Past the canyon's two ends the ground is whole.
    ground = mixed(high[..., None], ground[..., None], smooth(27.2, 25.4, abs(x)))[..., 0]

    sand = texture('desert/texture-variety-1024')
    c = mixed(rgb(222, 184, 132) * sand, rgb(206, 150, 100) * sand, smooth(-.6, 1.2, big + .4 * mid))
    # Red earth along the rim, broad enough to frame the cut from the normal distance, also where the land is only remembered.
    c = mixed(c, rgb(184, 100, 60) * (1 + .1 * small)[..., None], .85 * smooth(8.5, 1.5, rim_far + 1.6 * mid + .6 * small))
    c = mixed(c, rgb(122, 128, 74), .55 * smooth(.9, 1.5, .8 * mid + .5 * small))
    # On the bench: dusty aprons under the cliffs, then beds that follow its brink, with grey-green scrub.
    apron = mixed(rgb(150, 82, 54) * sand, rgb(172, 116, 78) * sand, smooth(.5, 4, rim_far + .8 * mid))
    lines = np.interp((from_river + .35 * mid).ravel() * 1.6, np.arange(80), np.random.default_rng(6).uniform(-1, 1, 80)).reshape(x.shape)
    apron = apron * (1 + .10 * lines + .06 * small)[..., None]
    apron = mixed(apron, rgb(138, 134, 92), .5 * smooth(.5, 1.4, .8 * small + .5 * mid) * smooth(1, 3, rim_far))
    c = mixed(c, apron, smooth(.4, .6, cut))
    # The river: slack jade water, pale where it breaks, between sandy banks.
    wide = (2.6 + .3 * mid) * half(x) / HALF
    threads = noise(x.shape, 3, 33)
    wet = mixed(rgb(118, 188, 182), rgb(172, 214, 200), smooth(-.8, 1.4, threads + .5 * mid))
    wet = mixed(wet, rgb(216, 228, 214), .7 * smooth(1.3, 2.1, threads + .6 * noise(x.shape, 9, 34)))
    shore = mixed(rgb(176, 138, 100), rgb(104, 118, 70), smooth(.2, 1, mid + .6 * small))
    c = mixed(c, shore, smooth(half(x) + .5, half(x) - .2, from_river) * (cut > .5))
    c = mixed(c, wet, smooth(wide + .12, wide - .12, from_river) * smooth(.3, .6, cut))
    c *= (1 + .03 * small)[..., None]
    # Its red ground gives way to the desert on a ragged line.
    alpha = np.maximum(cut, smooth(17, 7, rim_far + 3.4 * big + 1.4 * mid + .5 * small) * smooth(1.02, .84, out + .05 * big + .03 * mid))
    pack.ground('GrandCanyon', np.dstack([c, alpha]), ground.reshape(HIGH, 2, HIGH, 2).mean((1, 3)))

    parts = []
    middle = river[len(river) // 2]
    for path, at, seed in ((north, n_at, 21), (south, s_at, 22)):
        side = side_of(path, middle)
        foot = sampled(bench, path, off(path, side), 2.6) - .5
        tip = smooth(26.9, 25.4, abs(path[:, 0]))
        brow, wide = .25 + 1.95 * tip + 1.4 * ends(path[:, 0]), .15 + 1.3 * tip
        behind = (sampled(high, path, off(path, -side), w[:, None]) for w in (brow, brow + wide))
        parts.append(scarp(path, at, side, sampled(high, path, off(path, -side), 1.4), foot, .04 + .36 * ends(path[:, 0]), seed, brow=brow,
                           jag=.75 * ends(path[:, 0]), hem=(wide, *behind)))
    for side, seed in ((1, 23), (-1, 24)):
        rim = river + off(river, side) * half(river[:, 0])[:, None]
        parts.append(scarp(rim, r_at, -side, at_brink(rim, off(river, side)), deep(river[:, 0]), .17 * ends(river[:, 0]) + .01, seed, brow=.2 + 2 * ends(river[:, 0]), jag=.25, low=(.5, 1)))
    # The river and its banks, in the ground's own paint.
    reach = half(river[:, 0])[:, None] * np.array([-1, -.52, 0, .52, 1])
    z = deep(river[:, 0])[:, None] + [.5, .12, .05, .12, .5]
    parts.append(ribbon(river, off(river, 1), reach, z, np.zeros((len(river), 5, 2)), (0, 150, 255, 0), soft=True))
    parts += [butte(14.8, 11.6, 3.0, 1.9, .5, .4, BENCH - 1.4, 2, .30),
              butte(-9.4, 9.0, 1.7, 1.2, .9, -2.4, BENCH - 1.2, 3, .24), butte(4.0, 8.2, 2.2, 2.6, .2, -1.6, BENCH - 1.4, 5, .28)]
    body = joined(parts)
    body['open'] = np.ones(len(body['pos']))
    luck, trees = np.random.default_rng(4), []
    for px, py in luck.uniform(-31, 31, (900, 2)):
        i, j = int((py + 36) / 72 * PAINT), int((px + 36) / 72 * PAINT)
        if edge(px, py) > .92 or cut[i, j] > 0 or rim_far[i, j] < 1.8 or np.hypot(px - 2.9, py + 14.4) < 9 or from_roads(px, py) < 3.4:
            continue
        if luck.random() < .16 and all(np.hypot(px - t[0], py - t[1]) > 2.4 for t in trees):
            trees.append((px, py, luck.uniform(.12, .19), ('oakB', 'oakD')[len(trees) % 2]))
    pack.model('GrandCanyon', finish(joined([body, *grove(pack, trees, high, 6)]), ground))
    left, top, *_ = LAYERS
    pack.paint.paste(Image.fromarray((layers().clip(0, 1) * 255).round().astype(np.uint8)), (left, top))


def from_roads(x, y):
    """How far a place lies from every road that can cross this hex (`from_wonder_road` in ground.wgsl)."""
    gate = [np.array([np.cos(e * np.pi / 3), np.sin(e * np.pi / 3)]) * 31.18 for e in range(6)]
    north, south, rim, top, cape = (np.array(p) for p in ((-10.2, -6.2), (-25.1, 4.4), (-14, 22), (2.9, -14.4), (25, -9)))
    ways = [(north, top), (top, cape), (cape, gate[0]), (rim, gate[1]), (rim, gate[2]), (south, rim), (south, gate[3]), (top, gate[4]), (top, gate[5])]
    p = np.array([x, y])
    far = lambda a, b: np.hypot(*(p - a - (b - a) * np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)))
    return min(far(a, b) for a, b in ways)
