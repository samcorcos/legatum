"""The Giant's Causeway on the tabletop. The board opens a cove into the shores south-west of its headland, as with Ha Long Bay."""
import numpy as np
from PIL import Image, ImageDraw
from bay import waterline
from falls import BASALT, wall
from mountains import halved, scattered
from wonder_kit import (PAINT, SHEET, between, brim, distance, edge, field, foot as footing, held as kept, joined, line, mixed, noise, off, rgb, sampled, shrunk,
                        side_of, smooth, texture, wound)

# Where the tops and the sides of its columns lie on the sheet: so many squares across, from wet and dark to dry and pale.
STONES, SIDE, TOPS, SIDES = 17, 60, 1914, 1976
# The land's own height over the sea.
LAND = 5.7
# From the middle of a column to its corners: wide enough for its six sides to show at normal zoom.
WIDE = 2.4


def stones():
    """Weathered ends of basalt, and its sides with their cross joints."""
    out = np.zeros((SHEET[1] - TOPS, SHEET[0], 3))
    for k in range(STONES):
        t = k / (STONES - 1)
        base = rgb(98, 91, 82) + (rgb(184, 172, 148) - rgb(98, 91, 82)) * t
        n, m = noise((SIDE, SIDE), 9, 200 + k), noise((SIDE, SIDE), 2, 230 + k)
        top = base * (1.08 + .06 * n + .05 * m)[..., None]
        top = mixed(top, rgb(150, 146, 96), .45 * t * smooth(.9, 1.7, n + .4 * m))
        side = base * (.46 + .08 * noise((SIDE, SIDE), 6, 260 + k, (1.8, .3)) + .05 * m)[..., None]
        joints = np.zeros(SIDE)
        for y in np.random.default_rng(290 + k).uniform(6, 56, 4):
            joints += np.exp(-((np.arange(SIDE) - y) / 1.1) ** 2)
        side *= (1 - .35 * joints.clip(0, 1))[:, None, None]
        out[:SIDE, k * SIDE:][:, :SIDE] = top
        out[SIDES - TOPS:][:SIDE, k * SIDE:][:, :SIDE] = side
    return out


def columns(places, tops, shades, seed):
    """Six-sided columns, each a little out of true, from its top down under its neighbours."""
    luck, parts = np.random.default_rng(seed), []
    around = np.pi / 3 * np.arange(6) + np.pi / 6
    gap = np.hypot(places[:, None, 0] - places[None, :, 0], places[:, None, 1] - places[None, :, 1])
    for k, ((x, y), top, shade) in enumerate(zip(places, tops, shades)):
        higher = places[(gap[k] < 2 * WIDE) & (tops > top)] - [x, y]
        a = around + luck.uniform(-.06, .06, 6)
        r = WIDE * luck.uniform(.94, 1.01, 6)
        way = np.c_[np.cos(a), np.sin(a)]
        rim, lip = [x, y] + way * r[:, None], [x, y] + way * (r - .2)[:, None]
        left = shade * SIDE
        pos = [np.c_[lip, np.full(6, top)]]
        normal = [np.tile([0., 0, 1], (6, 1))]
        uv = [np.c_[left + 30 + 27 * way[:, 0], TOPS + 30 + 27 * way[:, 1]]]
        tris = [np.array([(0, i, i + 1) for i in range(1, 5)])]
        at = 6
        deep = min(top + 1.4, 6.5)
        for i in range(6):
            j = (i + 1) % 6
            out = (way[i] + way[j]) / np.linalg.norm(way[i] + way[j])
            # A side against a higher column does not show.
            hidden = (higher @ out > .9 * 1.7320508 * WIDE).any()
            for (p, zp), (q, zq), look, (v0, v1) in (((lip, top), (rim, top - .2), (*out * .7071068, .7071068), (2, 5)), ((rim, top - .2), (rim, top - deep), (*out, 0), (5, 58)))[:1 if hidden else 2]:
                pos.append(np.array([(*p[i], zp), (*p[j], zp), (*q[j], zq), (*q[i], zq)]))
                normal.append(np.tile(look, (4, 1)))
                u = left + 4 + 8.5 * i
                uv.append(np.array([(u, SIDES + v0), (u + 8.5, SIDES + v0), (u + 8.5, SIDES + v1), (u, SIDES + v1)]))
                tris.append(np.array([(0, 1, 2), (0, 2, 3)]) + at)
                at += 4
        parts.append(dict(pos=np.concatenate(pos), normal=np.concatenate(normal), uv=np.concatenate(uv) / SHEET, extra=np.zeros((at, 4), int),
                          tris=np.concatenate(tris)))
    return wound(joined(parts))


def causeway(pack):
    """A green headland ends in a cliff of dark columns. From its foot thousands more go down in steps and out into the sea."""
    x, y = field()
    small, mid, big = (noise(x.shape, s, 110 + k) for k, s in enumerate((3.5, 12, 40)))
    out = edge(x, y)
    brow, along = line([(-13.4, -23.4), (-10.4, -19.6), (-7.6, -14), (-3.6, -7), (3, -3), (9.6, -1.2), (13.4, 3.2), (16, 9.4), (20, 13.6), (24.6, 16)], .45)
    big_ = Image.new('L', (PAINT * 2,) * 2)
    ImageDraw.Draw(big_).polygon([tuple((p + 36) / 72 * PAINT * 2) for p in np.r_[brow, [(40, 24), (40, -40), (-23, -40)]]], fill=255)
    head = np.asarray(big_.resize((PAINT, PAINT), Image.BOX)) / 255.
    far = distance(x, y, brow)
    # The headland swells back from its brow and comes down to the land at the hex's sides.
    # Behind, its foot is round and uneven, so that the hex does not show.
    side = brim(x, y, big, mid)
    ease = smooth(.99, .62, side + (np.maximum(side, footing(x, y, big, mid)) - side) * smooth(4, 14, far))
    # Under a piece the hill stays full.
    ease = between(ease, np.maximum(ease, smooth(1., .64, side)), kept(x, y, (7.2, -12.4)))
    top = 13.2 + 2.6 * smooth(4, 16, far) + .5 * mid + .12 * small
    high = np.where(head > .5, LAND + (top - LAND) * ease, 0)
    ground = np.where(head > .02, np.where(head > .98, high, 0), 0)
    ground = np.where(shrunk(head, 11) < .98, 0, ground)

    face = side_of(brow, (-12, 12))
    back = off(brow, -face)
    # At both ends the edge goes down into the land, and behind it the turf ends in the hill.
    ends = smooth(0, 4.5, np.minimum(along, along[-1] - along))
    level = LAND - .5 + (sampled(high, brow, back, 1.6) - LAND + .5) * ends

    # A row of columns in every hex of a small grid, stepping down from the cliff; the longest reach is the causeway.
    luck, places = np.random.default_rng(111), []
    for j in range(-26, 27):
        for i in range(-24, 25):
            places.append(((i + .5 * (j % 2)) * WIDE * 1.7320508, j * WIDE * 1.5))
    turn = np.radians(14)
    places = np.array(places) @ np.array([[np.cos(turn), np.sin(turn)], [-np.sin(turn), np.cos(turn)]])
    places = places[edge(*places.T) < .86]
    a, b = (((places[:, k] + 36) / 72 * PAINT).astype(int) for k in (1, 0))
    from_ = far[a, b] * np.where(head[a, b] > .5, -1, 1)
    # How far out the steps go, by the place along the brow they come from.
    foot = np.hypot(places[:, None, 0] - brow[None, :, 0], places[:, None, 1] - brow[None, :, 1]).argmin(1)
    at = along[foot] / along[-1]
    reach = 8 + 15 * np.exp(-((at - .47) / .13) ** 2) + 5 * np.exp(-((at - .80) / .06) ** 2) + 1.2 * mid[a, b]
    t = from_ / reach
    rough = luck.normal(0, 1, len(places))
    tall = 10.4 * np.clip(1 - t, 0, 1) ** 1.25 + .3 * mid[a, b]
    # None stands over the turf it comes from.
    tall = np.minimum(tall, level[foot] - .3)
    # In clear steps, no two columns quite level.
    tall = 1.25 * np.ceil(tall / 1.25) + .26 * rough
    stray = (t > 1) & (t < 1.35) & (luck.random(len(places)) < .16)
    tall = np.where(stray, luck.uniform(.2, .9, len(places)), tall)
    keep = (from_ > -1.0) & ((t < 1) | stray) & (tall > .15)
    places, tall, rough = places[keep], tall[keep], rough[keep]
    shade = (smooth(.2, 6, tall) * 10 + 4 + 1.3 * rough).round().clip(0, STONES - 1).astype(int)
    steps = columns(places, tall, shade, 112)

    lush, dry = texture('grassland/texture-1024'), texture('plains/texture-1024')
    c = mixed(rgb(112, 126, 66) * lush, rgb(140, 142, 84) * dry, smooth(-.6, 1.3, big + .5 * mid))
    c = mixed(c, rgb(86, 100, 54) * lush, .6 * smooth(.6, 1.5, small + .4 * mid))
    slope = np.hypot(*np.gradient(high, 72 / PAINT))
    c = mixed(c, rgb(104, 94, 80) * (1 + .12 * small)[..., None], .7 * smooth(.8, 1.6, slope + .25 * small) * (head > .9))
    # Around the feet of the columns the water breaks.
    foam, shadow = waterline(steps['pos'][steps['tris']])
    sea = mixed(np.broadcast_to(rgb(46, 74, 80), c.shape), rgb(214, 226, 222), foam * smooth(-1.4, .2, small))
    c = mixed(sea, c, head > .5)
    grown = head * smooth(.99, .90, out + .05 * mid)
    alpha = np.where(head > .5, grown, np.maximum(.75 * foam, .5 * shadow) * smooth(1, .85, out))
    pack.ground('GiantsCauseway', np.dstack([c, alpha]), halved(ground))

    cliff = wall(BASALT, brow, along, face, level, -1.2, .7, 113, brow=4.4, behind=sampled(high, brow, back, 4.4) * ends + (LAND - .7) * (1 - ends) - .25)
    free = (head > .99) & (out < .92) & (far > 2) & (np.hypot(x - 7.2, y + 12.4) > 9)
    held = scattered(np.random.default_rng(114), 260, free, (.16, .25), 12)
    trees = [(px, py, s, ('oakB', 'oakD')[k % 2]) for k, (px, py, s) in enumerate(held[:18])]
    body = joined([cliff, steps])
    body['open'] = np.ones(len(body['pos']))
    pack.wooded('GiantsCauseway', body, trees, high, ground, 115, 4.4)
    pack.paint.paste(Image.fromarray((stones().clip(0, 1) * 255).round().astype(np.uint8)), (0, TOPS))
    # Its cliff's rock is Victoria Falls': whichever is built first puts it on the sheet.
    from falls import basalt
    pack.paint.paste(Image.fromarray((basalt().clip(0, 1) * 255).round().astype(np.uint8)), BASALT[:2])
