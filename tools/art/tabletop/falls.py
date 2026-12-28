"""Victoria Falls on the tabletop."""
import numpy as np
from PIL import Image, ImageDraw
from wonder_kit import (FALLS, FLOWS, HIGH, PAINT, ROCK, SHEET, STRIP, between, brim, coves, distance, edge, field, foot as footing, held, joined, line, mixed, noise,
                        off, on_rock, ribbon, rgb, sampled, scree, shrunk, side_of, smooth, texture, tucked)

# Where each picture of rock lies on the sheet: left, top, width, height. `wonders.py` had filled it down to 1544.
BASALT = 0, 1552, 1024, 150


def basalt():
    """Dark columns under a mossy brow, wet at the foot."""
    w, h = BASALT[2:]
    y = np.arange(h)[:, None] / h
    luck = np.random.default_rng(5)
    # Columns of uneven width, each its own shade, with a dark joint and a lit west side.
    cuts = np.cumsum(luck.uniform(7, 19, 200)) / 1.
    cuts = np.r_[0, cuts[cuts < w - 8], w]
    x = np.arange(w) + 0.
    warp = (2.5 * noise((h, w), 30, 1)).round()
    at = np.clip(x[None] + warp, 0, w - 1)
    k = np.searchsorted(cuts, at, 'right') - 1
    part = (at - cuts[k]) / (cuts[k + 1] - cuts[k])
    shade = luck.uniform(.72, 1.3, len(cuts))[k] * (1.18 - .42 * part) * (1 - .5 * smooth(.14, 0, np.minimum(part, 1 - part)))
    # Broken across here and there.
    beds = np.clip(noise((h, w), 5, 2, (.35, 1.6)) - 1.1, 0, 1)
    rough = 1 + .10 * noise((h, w), 1.6, 3, (1.6, .5)) + .12 * noise((h, w), 12, 4)
    c = mixed(np.broadcast_to(rgb(118, 100, 82), (h, w, 3)), rgb(82, 74, 68), smooth(-.8, 1, noise((h, w), 40, 6)))
    c = c * (shade * rough * (1 - .5 * beds))[..., None]
    moss = smooth(.35, .8, .62 - 1.5 * y + .32 * noise((h, w), 9, 7) + .18 * noise((h, w), 3, 8))
    green = mixed(np.broadcast_to(rgb(70, 84, 40), (h, w, 3)), rgb(118, 128, 58), smooth(-.6, 1, noise((h, w), 3, 9)))
    c = mixed(c, green, .9 * moss)
    c = mixed(c, rgb(44, 50, 50), .55 * smooth(.72, 1, y + .05 * noise((h, w), 14, 10)))
    return c


def wall(place, path, at, side, top, foot, lean, seed, brow=2.6, bulge=.5, behind=None):
    """A cliff along a line, facing `side`: a strip of the land's own paint behind its edge, then rock down to the foot in
    blocky buttresses. `top` and `foot` are heights along it, `behind` those of the strip's far side."""
    out, n = off(path, side), len(path)
    luck = np.random.default_rng(seed)
    top, foot = (np.broadcast_to(np.asarray(v, float), n) for v in (top, foot))
    # Buttresses two to five units wide.
    block, k = np.zeros(n), 0
    while k < n:
        long = max(int(luck.uniform(1.6, 4.4) / max(at[1], .1)), 1)
        block[k:k + long] = luck.uniform(-bulge, bulge)
        k += long
    steps = np.array([0, .16, .48, .8, 1])
    reach = np.c_[np.broadcast_to(-np.asarray(brow, float), n), block * .15, *(block * (1 - .3 * s) + lean * s + luck.uniform(-.22, .22, n) for s in steps[1:])]
    high = np.c_[top + .10, top + .14, *(top + (foot - top) * s + luck.uniform(-.35, .35, n) * (0 < s < 1) for s in steps[1:])]
    if behind is not None:
        high[:, 0] = behind
    tall = float((top - foot).max())
    down = (top[:, None] - high[:, 1:]) / tall
    # The picture goes on round the sheet's side: cut the wall there.
    parts, turn = [], np.floor(at * ROCK / (place[2] - 1)).astype(int)
    for t in np.unique(turn):
        i = np.flatnonzero(turn == t)
        i = np.arange(max(i[0], 0), min(i[-1] + 2, n))
        if len(i) < 2:
            continue
        uv = on_rock(place, np.minimum(at[i] - t * (place[2] - 1) / ROCK, (place[2] - 2) / ROCK)[:, None] + 0 * down[i], down[i], tall)
        parts.append(ribbon(path[i], out[i], reach[i][:, 1:], high[i][:, 1:], uv))
    rim = np.zeros((n, 2, 2)) + [(place[0] + 4) / SHEET[0], (place[1] + 4) / SHEET[1]]
    parts.append(ribbon(path, out, reach[:, :2], high[:, :2], rim, (0, 0, 255, 0)))
    return joined(parts)


def curtain(path, at, side, top, foot, throw, seed, ends=.8):
    """Falling water: it runs out over the edge, bends down and comes to the foot `throw` units out, in flutes."""
    out, n = off(path, side), len(path)
    luck = np.random.default_rng(seed)
    top, foot = (np.broadcast_to(np.asarray(v, float), n)[:, None] for v in (top, foot))
    t = np.array([0, 0, .03, .12, .3, .55, .8, 1])
    wave = sum(a * np.sin(at * f + p) for a, f, p in ((.30, 1.9, luck.uniform(0, 6)), (.22, 3.7, luck.uniform(0, 6)), (.16, .8, luck.uniform(0, 6))))
    # It draws in to nothing at its ends.
    close = smooth(0, ends, np.minimum(at - at[0], at[-1] - at))[:, None]
    reach = .15 + throw * np.sqrt(t)[None] * (.7 + .3 * close) + wave[:, None] * np.sqrt(t)[None] - 1.1 * (1 - close)
    # Seen from above and behind, the river runs on to a thin line of foam at its edge.
    reach[:, 0], reach[:, 1] = -.55, -.1
    high = top + (foot - top) * t[None]
    high[:, 0], high[:, 1] = top[:, 0] + .12, top[:, 0] + .13
    long = np.cumsum(np.hypot(np.diff(reach, axis=1, prepend=reach[:, :1]), np.diff(high, axis=1, prepend=high[:, :1])), axis=1)
    uv = np.stack([np.broadcast_to(at[:, None] + 3 * seed, long.shape), long], -1) / STRIP
    return ribbon(path, out, reach, high, uv, (FALLS, 170, 0, 0), soft=True)


def stream(path, at, wide, high, seed, lumps=.18):
    """Rushing water along a line, `wide` to each side."""
    out, across = off(path, 1), np.linspace(-1, 1, 7)
    luck = np.random.default_rng(seed)
    wide, high = (np.broadcast_to(np.asarray(v, float), len(path))[:, None] for v in (wide, high))
    reach = across[None] * wide
    z = high + lumps * luck.uniform(-1, 1, reach.shape)
    uv = np.stack([reach + 64, np.broadcast_to(at[:, None], reach.shape)], -1) / STRIP
    return ribbon(path, out, reach, z, uv, (FLOWS, 170, 0, 0), soft=True)


def victoria(pack):
    """A broad river runs through grassy islands to one long brow and drops into a slot across the hex. A gorge leads out of
    the slot to the south, between lower banks deep in bush."""
    x, y = field()
    small, mid, big = (noise(x.shape, s, 20 + k) for k, s in enumerate((4, 14, 46)))
    TOP, BANK, FLOOR = 13.5, 2.4, -6.
    # The brow, from the west to the east, and the far side of the slot in front of it.
    brow, along = line([(-23.4, -1.6), (-17, -1.2), (-11, .9), (-5, .2), (1, 1.6), (7, .6), (13, 1.6), (18.5, .2), (23.2, .9)], .4)
    lip = np.interp(x, brow[:, 0], brow[:, 1])
    gorge, down = line([(3.5, 5), (5, 11), (9.4, 16.5), (8.2, 22), (3.3, 26.5), (.2, 32.5)], .5)
    west, west_at = line([(-23.6, -1.2), (-24.2, 3), (-21, 7), (-14, 8.6), (-7, 8.4), (-1.6, 10), (.6, 13.4), (4.6, 17.6), (4, 21), (.2, 24.4), (-2.6, 28), (-3.6, 32)], .5)
    east, east_at = line([(23.4, 1.2), (24.4, 4.4), (21, 8), (15, 8.6), (10.6, 10), (11.6, 13), (14.2, 16.4), (13, 21.6), (8.6, 26), (5.2, 29), (4, 32)], .5)
    # What lies in the slot or the gorge: inside the outline of its walls and the brow.
    outline = np.r_[brow, east, west[::-1]]
    big_ = Image.new('L', (PAINT * 2,) * 2)
    ImageDraw.Draw(big_).polygon([tuple((p + 36) / 72 * PAINT * 2) for p in outline], fill=255)
    slot = np.asarray(big_.resize((PAINT, PAINT), Image.BOX)) / 255.
    north = y < lip
    out = edge(x, y)
    # Heights: the shelf falls away toward the hex's sides, steep where the painting has its cliffs.
    # Behind, its foot is round and uneven, clear of the hex's corners.
    back = smooth(3, 11, lip - y)
    # Coves draw the foot in from the hex's sides, but not the top, and none comes near the brow.
    cove = coves(x, y, (128, 12, .24), (152, 6, .15), (66, 7, .20), (43, 8, .22), (100, 5, .12)) * smooth(8, 15, lip - y)
    reach = out + (np.maximum(brim(x, y, big, mid), footing(x, y, big, mid)) - out) * back + .018 * mid
    ends = 1.0 - .04 * back - cove
    shelf = smooth(ends, .80 - .16 * back - .35 * cove, reach)
    # Under a piece the slope stays full: only the paint draws the foot in there, and between the coves spurs of rock stand out.
    spur = coves(x, y, (140, 5, .17), (112, 4, .15), (83, 6, .18), (54, 5, .15), (30, 5, .12)) * smooth(8, 15, lip - y)
    own, full = held(x, y, (0, -16.9)), out + (brim(x, y, big, mid) - out) * back + .018 * mid
    shelf = between(shelf, np.maximum(shelf, smooth(1.0, .80 - .16 * back + spur, full)), own) * (north | (y < lip + 2))
    bank = BANK * smooth(.98, .52, out + .05 * mid) + (.45 * mid + .7 * smooth(12, 20, np.hypot(x - 6, y - 14)) * big.clip(-1, 1)) * smooth(.98, .74, out)
    flank = smooth(20.5, 26.5, abs(x))
    high = np.where(north, TOP * shelf, np.maximum(bank, 0))
    # Beside the slot's ends the shelf comes down to the banks as a slope.
    slope = smooth(15, -3, y - lip) * smooth(22.5, 25, abs(x)) * shelf_side(out, mid) * TOP
    high = np.where(north, high, np.maximum(high, slope))
    # Islands stand a little over the river.
    river = smooth(-.12, .22, water_shape(x, y, lip, mid, small)) * north * between(
        smooth(.90 - .12 * back, .84 - .14 * back, reach + .6 * cove), smooth(.90 - .09 * back, .84 - .10 * back, out + .02 * mid), own)
    high = high - .55 * river * north
    gone = smooth(.99, .90, out)
    floor = FLOOR + 5.2 * smooth(23, 32, y)
    solid = high * (slot < .5) + floor * (slot >= .5)
    # The ground keeps clear of every cliff's face, behind it above and under it below.
    field_ = np.where(slot > .02, np.minimum(solid, floor), solid)
    low = shrunk(field_, 12)
    near = smooth(0, .4, np.asarray(Image.fromarray((slot * 255).astype(np.uint8)).resize((PAINT, PAINT))) / 255.)
    ground = np.where(shrunk(-slot, 12) < -.02, low, field_)
    small_high = ground.reshape(HIGH, 2, HIGH, 2).mean((1, 3))

    # ---- paint
    dry, lush = texture('plains/texture-1024'), texture('grassland/texture-1024')
    c = mixed(rgb(196, 170, 98) * dry, rgb(158, 152, 80) * dry, smooth(-.4, 1.2, big + .4 * mid))
    c = mixed(c, rgb(104, 118, 56) * lush, .85 * smooth(.2, 1.1, .8 * mid + .4 * small + 1.3 * smooth(9, 3, distance(x, y, np.r_[west, east])) - .2))
    c = mixed(c, rgb(120, 126, 62) * lush, .7 * smooth(-.5, .9, .7 * mid + .5 * small) * north)
    c *= (1 + .035 * small)[..., None]
    steep = np.hypot(*np.gradient(high, 72 / PAINT))
    c = mixed(c, rgb(112, 96, 74) * (1 + .12 * small + .10 * mid)[..., None], .8 * smooth(.7, 1.5, steep + .25 * small) * (slot < .1))
    # The river: blue slack water with pale threads that lengthen toward the brow.
    threads = noise(x.shape, 4, 31, (1.7, .28))
    wet = mixed(rgb(76, 112, 112), rgb(108, 144, 140), smooth(-1, 1.2, .6 * mid + .5 * threads))
    fast = .4 * smooth(5, 0, lip - y)
    wet = mixed(wet, rgb(232, 240, 238), np.clip((.12 + .75 * fast) * smooth(.9 - 1.1 * fast, 1.7 - .8 * fast, threads), 0, 1))
    shore = smooth(.25, .5, river) * smooth(.98, .7, river)
    c = mixed(c, wet, smooth(.45, .62, river))
    c = mixed(c, rgb(92, 82, 62), .55 * shore)
    # Under the falls all is foam, and the gorge's floor is dark rock.
    c = np.where((slot > .5)[..., None], rgb(120, 146, 150), c)
    c, own = scree(c, np.where(north, reach / ends, 0) * smooth(.2, .8, back), small, mid)
    pack.ground('VictoriaFalls', np.dstack([c, own]), small_high)

    # ---- the model
    parts = [wall(BASALT, brow, along, side_of(brow, (0, 30)), TOP - .55, FLOOR - .8, 1.0, 3, brow=3.2,
                  behind=tucked(ground, brow, off(brow, side_of(brow, (0, -30))), 3.2))]
    breaks = [(.2, 4.2), (5.0, 12.4), (12.9, 23.6), (24.3, 27.6), (28.6, 39.0), (39.7, 46.4)]
    for k, (a, b) in enumerate(breaks):
        i = np.flatnonzero((along >= a) & (along <= b))
        if len(i) > 3:
            parts.append(curtain(brow[i], along[i], side_of(brow, (0, 30)), TOP - .5, FLOOR + .5, 2.2 + .5 * (k % 2), k + 1))
    deep = lambda p: FLOOR + 5.2 * smooth(23, 32, p[:, 1]) - .8
    for path, at, seed, mid_ in ((west, west_at, 11, (0, 12)), (east, east_at, 12, (0, 12))):
        # The strip behind the edge reaches past the ground that was cut away under it, and ends in what is left.
        side = side_of(path, gorge[8])
        back_ = off(path, -side)
        top, low_ = sampled(high, path, back_, 1.6), smooth(7.5, 10.5, path[:, 1])
        parts.append(wall(BASALT, path, at, side, top, deep(path), .9, seed, brow=2.4 + 1.4 * low_,
                          behind=(top + .1) * (1 - low_) + (sampled(high, path, back_, 3.8) - .15) * low_))
    foot, foot_at = line([(-22, 2.6), (-14, 4.6), (-6, 4.4), (3, 5.2), (12, 4.8), (22, 4.2)], .6)
    parts.append(stream(foot, foot_at, np.interp(foot[:, 0], [-23, -16, 18, 23], [2.2, 5, 5, 2.6]), FLOOR + .35, 4, lumps=.32))
    parts.append(stream(gorge, down, np.interp(down, [0, 6, 20, 30], [5.5, 4.6, 3.9, 3.3]), FLOOR + .25 + 5.2 * smooth(23, 32, gorge[:, 1]), 5))
    luck = np.random.default_rng(9)
    # The river goes out of sight under trees.
    trees = [(-1.6, 32.3, .25, 'oakB'), (.5, 33., .22, 'oakA'), (2.4, 32.2, .27, 'oakD')]
    rim = np.r_[west, east]
    clump = smooth(-.1, .7, noise(x.shape, 17, 27) + .25 * mid)
    free = lambda px, py: distance(np.array([px]), np.array([py]), rim)[0]
    for px, py in luck.uniform(-31, 31, (2600, 2)):
        i, j = int((py + 36) / 72 * PAINT), int((px + 36) / 72 * PAINT)
        far = edge(px, py)
        up = py < np.interp(px, brow[:, 0], brow[:, 1])
        if far > .90 or slot[i, j] > 0 or river[i, j] > .1 or np.hypot(px, py + 16.9) < 9.5 or free(px, py) < 1.7:
            continue
        thick = clump[i, j] * (.12 + .88 * smooth(11, 3, free(px, py)) if not up else .5)
        size = luck.uniform(.22, .36) * (1.1 if not up else .9)
        if luck.random() < thick and all(np.hypot(px - t[0], py - t[1]) > 1.5 + 2.4 * size for t in trees):
            trees.append((px, py, size, ('oakA', 'oakB', 'oakD', 'oakB')[len(trees) % 4]))
    body = joined(parts)
    body['open'] = np.ones(len(body['pos']))
    pack.wooded('VictoriaFalls', body, trees, high, ground, 6, 4.6)
    left, top, w, h = BASALT
    pack.paint.paste(Image.fromarray((basalt().clip(0, 1) * 255).round().astype(np.uint8)), (left, top))
    return high


def shelf_side(out, mid):
    return smooth(1.0, .86, out + .018 * mid)


def water_shape(x, y, lip, mid, small):
    """Over 0 where the river runs: wide along the brow, in two arms round the island a piece stands on."""
    isle = np.hypot(x / 1.12, y + 16.9) + .9 * mid + .8 * np.sin(3 * np.arctan2(y + 16.9, x) + 1)
    arms = 1 - abs(np.hypot(x / 1.25, (y + 16.4)) - 13.2) / 3.6
    front = smooth(9.5, 6.5, lip - y)
    v = np.maximum(arms, 1.6 * front - .35)
    v = np.where(isle < 10.2, np.minimum(v, (isle - 9.4) / 2), v)
    # Small islands break the water behind the brow.
    for ix, iy, r in ((-13, -6.4, 2.2), (-5.2, -4.4, 1.5), (9.5, -5.6, 2.4), (16.6, -7.8, 2.6), (-18.6, -10.5, 2.4), (3.4, -3.4, 1.1)):
        v = np.minimum(v, (np.hypot((x - ix) / 1.7, y - iy) - r) / 1.6)
    return v + .16 * mid + .07 * small
