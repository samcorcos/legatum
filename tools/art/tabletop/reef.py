"""The Great Barrier Reef on the tabletop: a broken wall of coral between the deep sea and a pale lagoon, with patch reefs and low
wooded cays. It is paint over the sea floor; only the cays stand out of the water. A piece stands in the lagoon at (1.4, -9.4)."""
import numpy as np
from PIL import Image
from wonder_kit import PAINT, distance, edge, field, finish, grove, joined, line, mixed, noise, off, rgb, side_of, smooth, texture
from mountains import halved

# Each cay: x, y, how long and how wide, and which way it lies.
CAYS = ((-15.5, -13.5, 6.0, 3.7, -.5), (17.6, -5.2, 4.0, 2.7, .9), (-17.2, 10.4, 4.6, 3.0, .3))


def reef(pack):
    x, y = field()
    fine, small, mid, big = (noise(x.shape, s, 130 + k) for k, s in enumerate((2, 4.5, 13, 42)))
    # The outer wall runs down the seaward side in an S, broken by passes.
    wall, along = line([(16, -31), (22.5, -20), (24, -9), (19, 2), (17, 9), (8, 16), (-2, 18.5), (-10, 24), (-20, 27)], .4)
    far = distance(x, y, wall)
    a, b = x[2::4, 2::4], y[2::4, 2::4]
    near = np.hypot(a[..., None] - wall[:, 0], b[..., None] - wall[:, 1]).argmin(2)
    way = off(wall, side_of(wall, (30, 30)))
    out = (a - wall[near, 0]) * way[near, 0] + (b - wall[near, 1]) * way[near, 1]
    whole = lambda v: np.asarray(Image.fromarray(v.astype(np.float32)).resize((PAINT, PAINT), Image.BICUBIC))
    s = far * np.clip(whole(np.where(out > 0, 1., -1.)) * 3, -1, 1) + .55 * mid + .25 * small
    at = whole(along[near]) + .5 * small
    passes = sum(np.exp(-((at - p) / w) ** 2) for p, w in ((13, 1.3), (31, 1.6), (47, 1.1), (62, 1.5)))
    # Broad enough to be told from the normal distance.
    crest = smooth(-5.2, -4.0, s) * smooth(1.7, 1., s) * smooth(.55, .3, passes)
    # The lagoon: sand and shallows, deeper in the middle, with patch reefs, most of them rings.
    depth = smooth(-.9, 1.3, big + .5 * mid + .25 * small)
    shoal = rgb(158, 206, 188)
    c = mixed(shoal, rgb(98, 168, 164), depth)
    c = mixed(c, rgb(58, 136, 148), smooth(1.1, 2.1, big + .35 * mid))
    c = c * (1 + .035 * small + .03 * fine)[..., None]
    # Seaward it falls away: a green slope cut by grooves, then the deep.
    grooves = .5 + .5 * np.sin(at * 3.1 + 1.4 * small)
    slope = mixed(rgb(58, 140, 140), rgb(14, 48, 82), smooth(.4, 4.2, s + 1.3 * grooves))
    c = mixed(c, slope, smooth(-.2, 1., s))
    luck, heads = np.random.default_rng(131), []
    for px, py in luck.uniform(-28, 28, (300, 2)):
        i, j = int((py + 36) / 72 * 512), int((px + 36) / 72 * 512)
        # A few large ones: many small ones only make it grey from afar.
        r = luck.uniform(1.7, 3.6) if len(heads) < 11 else luck.uniform(.5, 1.1)
        if len(heads) < 26 and s[i, j] < -6.5 - r and edge(px, py) < .93 and np.hypot(px - 1.4, py + 9.4) > 5 + r and all(np.hypot(px - a, py - b) > 1.25 * (r + q) for a, b, q in heads) \
                and all(np.hypot(px - k[0], py - k[1]) > k[2] + r + 1 for k in CAYS):
            heads.append((px, py, r))
    coral, halo = crest, smooth(-10.5, -5., s) * smooth(.6, -1., s) * smooth(.7, .3, passes)
    for k, (px, py, r) in enumerate(heads):
        turn, long = luck.uniform(0, 3.14), luck.uniform(1, 1.7)
        dx, dy = x - px, y - py
        u, v = (dx * np.cos(turn) + dy * np.sin(turn)) / long, -dx * np.sin(turn) + dy * np.cos(turn)
        d = np.hypot(u, v) * (1 + .16 * mid + .14 * small)
        body = smooth(r, r - .35, d)
        if r > 1.5:
            body = body * smooth(.42 * r, .42 * r + .4, d + .25 * small)
        coral, halo = np.maximum(coral, body), np.maximum(halo, .8 * smooth(r + 1.3, r, d))
    c = mixed(c, rgb(196, 222, 196), .8 * halo * (1 - coral))
    # Coral in knots and branches, tan above and dark at its foot.
    knots = smooth(-1.6, 1.4, small + .7 * fine)
    flesh = mixed(rgb(112, 78, 52), rgb(190, 142, 92), knots)
    flesh = mixed(flesh, rgb(170, 108, 92), .4 * smooth(.3, 1.7, noise(x.shape, 14, 140)))
    flesh = mixed(flesh, rgb(92, 128, 96), .4 * smooth(.5, 1.8, noise(x.shape, 16, 141)))
    foot = np.roll(np.roll(coral, 3, 0), 2, 1) * (1 - coral)
    c = mixed(c, rgb(28, 74, 84), .55 * foot)
    c = mixed(c, flesh, smooth(.35, .65, coral))
    # Swell breaks on the wall's seaward lip.
    foam = np.exp(-((s - 1.3 - .3 * small) / .5) ** 2) * smooth(.5, .2, passes) * smooth(-1.6, -.2, noise(x.shape, 7, 142))
    c = mixed(c, rgb(226, 236, 230), .9 * foam)

    high, trees = np.zeros(x.shape), []
    land = np.zeros(x.shape)
    grass = mixed(rgb(84, 104, 54), rgb(120, 126, 72), smooth(-.6, 1.2, small)) * texture('grassland/texture-1024')
    for k, (px, py, long, wide, turn) in enumerate(CAYS):
        dx, dy = x - px, y - py
        d = np.hypot((dx * np.cos(turn) + dy * np.sin(turn)) / long, (-dx * np.sin(turn) + dy * np.cos(turn)) / wide) + .07 * mid + .03 * small
        c = mixed(c, rgb(172, 208, 188), .9 * smooth(1.75, 1.15, d))
        c = mixed(c, rgb(232, 238, 228), .8 * np.exp(-((d - 1.1) / .045) ** 2))
        c = mixed(c, mixed(rgb(190, 168, 122), rgb(226, 208, 166), smooth(1.05, .8, d)), smooth(1.08, 1.02, d))
        c = mixed(c, grass, smooth(.78, .68, d + .05 * small))
        high = np.maximum(high, 1.7 * smooth(1.12, .55, d))
        land = np.maximum(land, smooth(1.1, 1.0, d))
        for _ in range(60):
            a, q = luck.uniform(0, 6.28), np.sqrt(luck.random()) * .6
            u, v = np.cos(a) * q * long, np.sin(a) * q * wide
            tx, ty, size = px + u * np.cos(turn) - v * np.sin(turn), py + u * np.sin(turn) + v * np.cos(turn), luck.uniform(.13, .2)
            if all(np.hypot(tx - t[0], ty - t[1]) > 1.5 for t in trees):
                trees.append((tx, ty, size, ('oakB', 'oakD')[len(trees) % 2]))
    # Its shallows thin out into the sea sooner in some places than in others.
    ragged = edge(x, y) + .10 * big + .07 * mid + .02 * small
    # The deep only tints the sea it joins, so no line shows where the hex ends. What is whole is no water (`painted` in ground.wgsl).
    alpha = np.maximum(.84 * smooth(1.0, .72, ragged) * smooth(.985, .88, edge(x, y)) * (1 - .55 * smooth(3, 8, s)), land)
    pack.ground('GreatBarrierReef', np.dstack([c, alpha]), halved(high))
    pack.model('GreatBarrierReef', finish(joined(grove(pack, trees, high, 143)), high))
