"""Uluru and Mount Fuji on the tabletop. Neither has a face too steep for the board's own ground."""
import numpy as np
from wonder_kit import HIGH, PAINT, edge, field, finish, grove, joined, mixed, noise, rgb, smooth, texture

halved = lambda z: z.reshape(HIGH, 2, HIGH, 2).mean((1, 3))


def scattered(luck, count, free, sizes, gap):
    """Places for trees where the ground is free, none closer than its crown allows."""
    places = luck.uniform(-31, 31, (count, 2))
    i, j = (((places[:, k] + 36) / 72 * PAINT).astype(int) for k in (1, 0))
    size, held = luck.uniform(*sizes, count), np.zeros((0, 3))
    for (x, y), s in zip(places[free[i, j]], size[free[i, j]]):
        if (np.hypot(held[:, 0] - x, held[:, 1] - y) > .8 + gap * np.maximum(held[:, 2], s)).all():
            held = np.r_[held, [[x, y, s]]]
    return held


def uluru(pack):
    """One long low rock with a level back and steep, furrowed sides, on red sand. The road goes round it at 28.8 by 26.3."""
    x, y = field()
    small, mid, big = (noise(x.shape, s, 80 + k) for k, s in enumerate((3.5, 12, 40)))
    turn = np.radians(-9)
    u, v = x * np.cos(turn) + y * np.sin(turn), -x * np.sin(turn) + y * np.cos(turn)
    # A long oval, fuller in the west, with a few broad bays in its outline.
    a = np.arctan2(v * 1.9, u)
    r = np.hypot(u / 25.5, v / 13.6) / (1 + .045 * np.sin(3 * a + .6) + .035 * np.sin(5 * a + 2.1) + .02 * np.sin(9 * a))
    # Furrows run down from the back, closer together than the board's ground can show: those are paint.
    flute = np.cos(23 * a + 2.4 * np.sin(4 * a + 1) + .5 * mid)
    r_ = r + .045 * flute * smooth(.55, .95, r)
    wall = smooth(1., .74, r_)
    top = 11.3 + 1.5 * smooth(.9, -.7, u / 25.5) + .5 * np.sin(2 * a + 1) * smooth(.2, .7, r) - 1.3 * smooth(.35, .8, r) ** 2
    high = top * wall ** .8
    # Every piece on it stands on level rock in the middle.
    high = mixed(high[..., None], 12.1, smooth(9, 6, np.hypot(x, y)))[..., 0]
    skirt = .9 * smooth(1.35, 1., r) * (r > 1) + .18 * mid * smooth(.9, .7, edge(x, y))
    high = np.where(r_ < 1, np.maximum(high, .9), skirt) * smooth(.99, .92, edge(x, y))

    sand = texture('desert/texture-variety-1024')
    out = edge(x, y)
    c = mixed(rgb(178, 124, 90) * sand, rgb(164, 106, 78) * sand, smooth(-.5, 1.2, big + .4 * mid))
    # Its red ground pales and greens toward the land round it.
    c = mixed(c, rgb(178, 150, 98) * sand, .8 * smooth(.78, 1., out + .07 * mid + .03 * small))
    scrub = smooth(.55, 1.2, .8 * small + .6 * mid) * smooth(1.05, 1.2, r)
    c = mixed(c, rgb(128, 124, 74), .65 * scrub)
    # Muted rust: beds laid on end run along the back, and the sides carry dark streaks where water runs down.
    streak = noise(x.shape, 5, 84)
    along = np.interp((u * .25 + v + 1.2 * mid).ravel() * 1.4 + 40, np.arange(100), np.random.default_rng(8).uniform(-1, 1, 100)).reshape(x.shape)
    rock = mixed(rgb(144, 90, 70), rgb(166, 110, 86), smooth(-1, 1, big + .5 * streak))
    rock = rock * (1 + .07 * along * smooth(.95, .6, r) + .04 * small)[..., None]
    side = smooth(.58, .84, r_)
    fine = np.cos(47 * a + 3 * np.sin(5 * a) + .8 * mid)
    rock = rock * (1 - side * (.30 * smooth(.2, -.9, flute) + .12 * smooth(.2, -.8, fine)))[..., None]
    rock = mixed(rock, rgb(82, 54, 46), .45 * side * smooth(1., 1.9, streak + .5 * small))
    # A few hollows at the foot.
    hollow = smooth(.90, .95, r_) * smooth(1.02, .97, r_) * smooth(.75, 1.4, noise(x.shape, 9, 86))
    rock = mixed(rock, rgb(66, 44, 40), .75 * hollow)
    c = mixed(c, rock, smooth(1.01, .97, r_))
    # It ends on a ragged line, further out in some places than in others.
    alpha = smooth(1.62, 1.18, r + .17 * big + .07 * mid + .03 * small)
    pack.ground('Uluru', np.dstack([c, alpha]), halved(high))
    # Bushes in a few loose groups.
    free = (out < .90) & (r > 1.10) & (abs(np.hypot(x / 28.8, y / 26.3) - 1) * 27 > 2.4) & (noise(x.shape, 15, 89) > .75)
    held = scattered(np.random.default_rng(87), 1600, free, (.10, .20), 5)
    trees = [(px, py, s, ('oakB', 'oakD')[k % 2]) for k, (px, py, s) in enumerate(held[:32])]
    pack.model('Uluru', finish(joined(grove(pack, trees, high, 88)), high))


def fuji(pack):
    """One clean cone, alike from every side and as wide as its hex, with snow down its shoulders and dark woods at its foot."""
    x, y = field()
    small, mid, big = (noise(x.shape, s, 90 + k) for k, s in enumerate((3.5, 12, 40)))
    out, a, far = edge(x, y), np.arctan2(y, x), np.hypot(x, y)
    # From round at the top to nearly the hex's own shape at the foot.
    r = far / 31.2 + (out - far / 31.2) * smooth(.45, 1, out)
    gully = .5 * np.cos(17 * a + .8 * mid * r) + .3 * np.cos(29 * a + 1 + .8 * mid * r) + .2 * np.cos(46 * a + 2)
    # Higher than any mountain about it. The slope steepens evenly all the way up from a broad foot, and is cut off at a
    # small level crater.
    slope = lambda q: 60 * np.clip(1 - q / .98, 0, 1) ** 1.4
    high = np.minimum(slope(r), slope(.095)) - 1.6 * smooth(.08, .03, r)
    high = high - 1.3 * (.5 + .5 * gully) * smooth(.12, .28, r) * smooth(.85, .5, r)
    high = high * smooth(1., .93, out)

    lush = texture('grassland/texture-1024')
    ash = mixed(rgb(92, 97, 110), rgb(120, 116, 116), smooth(-.8, 1, mid + .4 * small))
    c = ash * (1 + .17 * gully * smooth(.15, .35, r) + .06 * small)[..., None]
    woods = smooth(.70, .84, r + .07 * mid + .03 * small)
    green = mixed(rgb(84, 92, 62) * lush, rgb(114, 118, 78) * lush, smooth(-.5, 1.2, mid + .6 * small))
    c = mixed(c, green, woods)
    c = mixed(c, rgb(142, 138, 92) * lush, .8 * smooth(.88, 1, out + .05 * mid))
    # Snow lies deep to the shoulders and reaches down the gullies in tongues of uneven length.
    reach = .44 + .10 * np.sin(3 * a + .7) * .5 + .17 * (-gully) + .05 * mid * .6 + .06 * noise(x.shape, 7, 95) * .6
    snow = smooth(.02, -.02, r - reach)
    white = mixed(rgb(206, 214, 226), rgb(250, 249, 244), smooth(-.8, .6, gully + .4 * small))
    c = mixed(c, white, snow)
    c = mixed(c, rgb(120, 112, 110), .75 * smooth(.055, .03, r))
    # Its foot runs out into the land round it on a ragged line.
    pack.ground('MountFuji', np.dstack([c, smooth(1., .84, out + .07 * mid + .09 * big)]), halved(high))
    # Pines in a few woods on the lowest slopes, not all the way round.
    free = (r > .68) & (out < .90) & (big + .4 * mid > .05)
    held = scattered(np.random.default_rng(97), 1500, free, (.20, .30), 9)
    for name, keep in (('MountFuji', lambda p: True), ):
        trees = [(px, py, s, ('firA', 'firB', 'oakC')[k % 3]) for k, (px, py, s) in enumerate(held) if keep((px, py))]
        pack.model(name, finish(joined(grove(pack, trees, high, 98)), high))
