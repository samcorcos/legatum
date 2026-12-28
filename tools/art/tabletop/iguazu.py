"""Iguazu Falls on the tabletop."""
import numpy as np
from PIL import Image, ImageDraw
from falls import BASALT, curtain, stream, wall
from wonder_kit import (HIGH, PAINT, between, brim, coves, distance, edge, field, foot as footing, held as kept, joined, line, mixed, noise, off, rgb, ribbon, sampled, scree, shrunk,
                        side_of, smooth, texture, tucked)


def inside(*lines):
    """How much of each texel lies within an outline."""
    big = Image.new('L', (PAINT * 2,) * 2)
    ImageDraw.Draw(big).polygon([tuple((p + 36) / 72 * PAINT * 2) for p in np.concatenate(lines)], fill=255)
    return np.asarray(big.resize((PAINT, PAINT), Image.BOX)) / 255.


def iguazu(pack):
    """A river breaks over a horseshoe of cliffs deep in jungle. In the west it lands on a shelf and falls a second time; in the
    east it falls all the way into the gorge, which leads out to the south."""
    x, y = field()
    small, mid, big = (noise(x.shape, s, 60 + k) for k, s in enumerate((4, 14, 46)))
    TOP, SHELF, FLOOR, BANK = 14., 5., -5.5, 6.
    brow, along = line([(-23.4, 6), (-20.6, .6), (-15.4, -3.2), (-9.4, -4.2), (-3.4, -7), (3.6, -7.2), (9.4, -4.8), (12.4, -.6), (16.4, .4), (20, 3.6), (22.4, 7.6)], .4)
    low, low_at = line([(-22, 10.4), (-17, 8.6), (-11.6, 9.4), (-6.6, 6.4), (-2, 6.2), (1.2, 2.4), (1.6, -2.4), (3.6, -7.2)], .4)
    west, west_at = line([(-22, 10.4), (-18, 13.6), (-12, 14.8), (-7.6, 17), (-7, 21), (-5.6, 26), (-4.6, 32.4)], .5)
    east, east_at = line([(22.4, 7.6), (18, 10.6), (12.6, 11.4), (9.4, 15), (9, 20), (6.4, 25), (4.6, 32.4)], .5)
    joins = int(np.hypot(*(brow - low[-1]).T).argmin())
    shelf = inside(brow[:joins + 1], low[::-1])
    gulf = inside(low, brow[joins:], east, west[::-1])
    cut = np.maximum(shelf, gulf)
    lip = np.interp(x, brow[:, 0], brow[:, 1])
    out, rims = edge(x, y), distance(x, y, np.r_[brow, low, west, east])
    north = y < lip
    floor = FLOOR + 5. * smooth(23, 32, y)
    # The land steps down from the river's level to the jungle's on both sides of the gorge.
    side = smooth(1., .82, out + .02 * mid)
    round_ = smooth(1., .70, brim(x, y, big, mid))
    south = BANK * round_ * smooth(33, 12, y + .5 * abs(x)) + .5 * mid + .8 * smooth(.2, 1.2, big)
    back = smooth(3, 11, lip - y)
    # Behind, its foot is round. Coves draw it in from the hex's sides, but not the top, and none comes near the brow.
    cove = coves(x, y, (121, 8, .19), (143, 10, .23), (62, 12, .24), (38, 6, .14), (92, 6, .10)) * smooth(7, 14, lip - y)
    reach = out + (np.maximum(brim(x, y, big, mid), footing(x, y, big, mid)) - out) * back + .018 * mid
    ends = 1. - .04 * back - cove
    land = smooth(ends, .80 - .16 * back - .35 * cove, reach)
    # Under a piece the slope stays full: only the paint draws the foot in there, and between the coves spurs of rock stand out.
    spur = coves(x, y, (132, 4, .15), (106, 5, .18), (77, 5, .16), (50, 4, .17), (26, 5, .12)) * smooth(7, 14, lip - y)
    own, full = kept(x, y, (2.2, -16.2)), out + (brim(x, y, big, mid) - out) * back + .018 * mid
    land = np.where(north, TOP * between(land, np.maximum(land, smooth(1., .80 - .16 * back + spur, full)), own), 0)
    ease = smooth(9, -2, y - lip) * smooth(19, 23, abs(x)) * side * TOP
    high = np.where(north, land, np.maximum(south, ease))
    isle = np.hypot(x - 2.2, y + 16.2) + .9 * mid + .8 * np.sin(3 * np.arctan2(y + 16.2, x - 2.2) + 2)
    arms = 1 - abs(np.hypot((x - 2.2) / 1.25, y + 15.8) - 13.) / 3.4
    front = smooth(8, 5.4, lip - y)
    v = np.maximum(arms, 1.5 * front - .35)
    v = np.where(isle < 10, np.minimum(v, (isle - 9.2) / 2), v)
    for ix, iy, r in ((-15.4, -7.6, 1.9), (-8.6, -7.4, 1.5), (9.8, -8.6, 1.6), (15.6, -3.4, 1.5), (-20, -6, 2)):
        v = np.minimum(v, (np.hypot((x - ix) / 1.5, y - iy) - r) / 1.5)
    river = smooth(-.12, .22, v + .16 * mid + .07 * small) * north * between(
        smooth(.90 - .12 * back, .84 - .14 * back, reach + .6 * cove), smooth(.90 - .09 * back, .84 - .10 * back, out + .02 * mid), own)
    high = high - .55 * river
    level = np.where(shelf > .5, SHELF - .5, floor)
    solid = np.where(cut > .5, level, high)
    field_ = np.where(cut > .02, np.minimum(solid, level), solid)
    ground = field_
    for part in (cut, gulf):
        ground = np.where(shrunk(-part, 12) < -.02, np.minimum(ground, shrunk(field_, 12)), ground)

    lush, dry = texture('grassland/texture-1024'), texture('plains/texture-1024')
    c = mixed(rgb(84, 102, 48) * lush, rgb(58, 76, 38) * lush, smooth(-.6, 1.2, mid + .5 * small))
    c = mixed(c, rgb(128, 122, 66) * dry, .6 * smooth(.6, 1.5, big + .4 * small))
    steep = np.hypot(*np.gradient(high, 72 / PAINT))
    c = mixed(c, rgb(92, 78, 60) * (1 + .12 * small)[..., None], .7 * smooth(.8, 1.6, steep + .25 * small) * (cut < .1))
    threads = noise(x.shape, 4, 61, (1.7, .28))
    wet = mixed(rgb(82, 112, 110), rgb(120, 146, 140), smooth(-1, 1.2, .6 * mid + .5 * threads))
    fast = .6 * smooth(5, 0, lip - y)
    wet = mixed(wet, rgb(232, 240, 236), np.clip((.12 + .75 * fast) * smooth(.9 - 1.1 * fast, 1.7 - .8 * fast, threads), 0, 1))
    c = mixed(c, wet, smooth(.45, .62, river))
    c = mixed(c, rgb(74, 66, 50), .55 * smooth(.25, .5, river) * smooth(.98, .7, river))
    c = np.where((cut > .5)[..., None], rgb(126, 150, 148), c)
    # The water lies calm on the shelf between the two falls.
    calm = mixed(rgb(96, 142, 148), rgb(138, 178, 178), smooth(-1, 1.4, .7 * mid + .4 * small))
    c = mixed(c, calm, smooth(.3, .6, shelf))
    c, own = scree(c, np.where(north, reach / ends, 0) * smooth(.2, .8, back), small, mid)
    pack.ground('IguazuFalls', np.dstack([c, own]), ground.reshape(HIGH, 2, HIGH, 2).mean((1, 3)))

    down = side_of(brow, (0, 6))
    foot = np.where(np.arange(len(brow)) < joins, SHELF, FLOOR)
    level_at = lambda px: np.minimum(TOP, np.interp(abs(px), [19.5, 23.4], [TOP, 9.5])) - .5
    parts = [wall(BASALT, brow, along, down, level_at(brow[:, 0]), foot - .8, .8, 31, brow=3., behind=tucked(ground, brow, off(brow, -down), 3.))]
    for k, (a, b) in enumerate([(2.6, 6.4), (7.2, 13.6), (14.4, 17), (17.8, 23.6), (24.0, 33.4), (34.2, 38.6), (39.6, 43.4), (44.6, 48.4)]):
        i = np.flatnonzero((along >= a) & (along <= b))
        if len(i) > 3:
            parts.append(curtain(brow[i], along[i], down, level_at(brow[i][:, 0]) + .05, foot[i] + .4, 1.9 + .4 * (k % 2), 1 + k))
    under = side_of(low, (4, 14))
    parts.append(wall(BASALT, low, low_at, under, SHELF - .3, FLOOR - .8, .8, 32, brow=2.4))
    for k, (a, b) in enumerate([(2.4, 12.6), (14.0, 22.4), (23.6, 30.6)]):
        i = np.flatnonzero((low_at >= a) & (low_at <= b))
        if len(i) > 3:
            parts.append(curtain(low[i], low_at[i], under, SHELF - .2, FLOOR + .5, 1.8 + .4 * (k % 2), 10 + k))
    for path, at, seed in ((west, west_at, 33), (east, east_at, 34)):
        s = side_of(path, (1, 18))
        parts.append(wall(BASALT, path, at, s, sampled(high, path, off(path, -s), 1.6), FLOOR + 5. * smooth(23, 32, path[:, 1]) - .8, .9, seed, brow=2.4))
    # Rushing water: on the shelf, in the pool under both falls, and down the gorge.
    ledge, ledge_at = line([(-21.6, 7), (-16.6, 3.6), (-10.6, 3), (-5, .6), (-.6, -2.6), (2.6, -6)], .6)
    wide = np.interp(ledge[:, 0], [-21.6, -16, -4, 2.6], [2.4, 5.6, 6.4, 1.6])[:, None] * np.linspace(-1, 1, 5)
    # In the ground's own paint.
    parts.append(ribbon(ledge, off(ledge, 1), wide, np.full(wide.shape, SHELF - .1), np.zeros((*wide.shape, 2)), (0, 200, 255, 0), soft=True))
    pool, pool_at = line([(8, -5), (8.6, 0), (6, 5), (2.4, 10), (1, 16), (1.6, 21), (.6, 26.5), (0, 32.4)], .6)
    parts.append(stream(pool, pool_at, np.interp(pool_at, [0, 6, 12, 17, 22, 28, 38], [4, 8, 11, 13, 8.4, 7, 5]), FLOOR + .3 + 5. * smooth(23, 32, pool[:, 1]), 36, lumps=.28))
    side_pool, side_at = line([(-19.6, 11.6), (-13, 12), (-6, 12), (3, 9), (12, 6), (20, 6.6)], .6)
    parts.append(stream(side_pool, side_at, np.interp(side_pool[:, 0], [-20, -13, 12, 20], [.8, 3, 4.6, 1.6]), FLOOR + .25, 37, lumps=.28))

    luck, trees = np.random.default_rng(38), []
    places = luck.uniform(-31, 31, (3200, 2))
    i, j = (((places[:, k] + 36) / 72 * PAINT).astype(int) for k in (1, 0))
    up = places[:, 1] < lip[i, j]
    size = luck.uniform(.27, .43, len(places)) * np.where(up, .85, 1)
    free = ((brim(x, y, big, mid) + .04 * mid)[i, j] < .93) & (cut[i, j] == 0) & (river[i, j] < .1) & (isle[i, j] > 9.4) & (rims[i, j] > 1.5)
    held = np.zeros((0, 3))
    for (px, py), s in zip(places[free], size[free]):
        if (np.hypot(held[:, 0] - px, held[:, 1] - py) > 1.3 + 3.35 * np.maximum(held[:, 2], s)).all():
            held = np.r_[held, [[px, py, s]]]
            trees.append((px, py, s, ('oakA', 'oakB', 'oakD', 'oakB')[len(trees) % 4]))
    body = joined(parts)
    body['open'] = np.ones(len(body['pos']))
    pack.wooded('IguazuFalls', body, trees, high, ground, 39, 4.4)
