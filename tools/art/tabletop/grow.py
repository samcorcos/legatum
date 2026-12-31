"""Work out how a finer mesh of a unit grows out of its next coarser one.

Every corner of the finer mesh gets a start: a place just under the coarser surface, with that surface's own direction, paint and bones.
The coarser mesh comes along as an underlay, whose corners go the same way: from their own places to just under the finer surface. At the
start only the underlay shows, which is the coarser copy to the last corner, in every pose. At the end only the finer mesh shows.

- A triangle whose corners start on parts that lie apart would stretch between them. It starts as a point instead.
- A corner on a seam of the other mesh's paint is split, so that each side starts with its own paint. Each part of a mesh starts with the
  paint of as few parts as it can, or a figure of many small parts would be split nearly everywhere."""
from multiprocessing import Pool
import numpy as np

SIDE = 2.           # What it costs, in square map units, to start on a surface that faces the other way.
LIMB = 4.           # And on one that hangs on other bones.
STRETCH = 0.12      # Map units a starting triangle may leave the coarser surface.
UNDER = 0.04        # Map units that a hidden surface lies under the one that shows.
DEEP = 0.8          # The most that a corner of the underlay goes in at the end, so that it stands out nowhere past the finer outline.
THICK = 0.4         # And the most of the thickness there, or it would come out on the other side.
BORDER = 0.3        # And that a border between two paints may start away from where the coarser copy has it.
EDGE = 0.05         # Two faces this near to a place meet there.
CELL = 1.5          # And the size of what grows out of one point.
BLOCK = 64


def on_triangles(p, a, b, c):
    """The nearest place on each triangle to each point: shares of its corners and the squared distance. Shapes broadcast."""
    ab, ac, ap = b - a, c - a, p - a
    dot = lambda x, y: np.einsum('...i,...i->...', x, y)
    d00, d01, d11, d20, d21 = dot(ab, ab), dot(ab, ac), dot(ac, ac), dot(ap, ab), dot(ap, ac)
    whole = np.maximum(d00 * d11 - d01 * d01, 1e-12)
    v, w = (d11 * d20 - d01 * d21) / whole, (d00 * d21 - d01 * d20) / whole
    inside = (v >= 0) & (w >= 0) & (v + w <= 1)
    # Else on one of its sides.
    t1 = np.clip(d20 / np.maximum(d00, 1e-12), 0, 1)
    t2 = np.clip(d21 / np.maximum(d11, 1e-12), 0, 1)
    bc = c - b
    t3 = np.clip(dot(p - b, bc) / np.maximum(dot(bc, bc), 1e-12), 0, 1)
    nil = np.zeros_like(t1)
    vs, ws = np.stack([v, t1, nil, 1 - t3]), np.stack([w, nil, t2, t3])
    off = ap[None] - vs[..., None] * ab[None] - ws[..., None] * ac[None]
    far = dot(off, off)
    far[0] = np.where(inside, far[0], np.inf)
    k = far.argmin(0)[None]
    v, w, far = (np.take_along_axis(x, k, 0)[0] for x in (vs, ws, far))
    return np.stack([1 - v - w, v, w], -1), far


def _block(job):
    p, n, limb, tri, facing, limbs, most = job
    low, high = p.min(0), p.max(0)
    gap = (np.maximum(np.maximum(tri.min(1) - high, low - tri.max(1)), 0) ** 2).sum(1)
    # Nothing further than the nearest corner and all that can be added can win, nor anything that costs more than a middle.
    reach = np.linalg.norm(tri[:, 0] - (low + high) / 2, axis=1).min() + np.linalg.norm(high - low) / 2
    near = np.nonzero(gap <= reach ** 2 + most)[0]

    def added(near):
        cost = 0.
        if n is not None:
            cost = cost + SIDE * (1 - n @ facing[near].T) / 2
        if limb is not None:
            cost = cost + LIMB * ~limbs[near][:, limb].T
        return cost

    middle = tri[near].mean(1)
    rough = ((p[:, None] - middle[None]) ** 2).sum(-1) + added(near)
    near = near[gap[near] <= rough.min(1).max() + 1e-9]
    share, far = on_triangles(p[:, None], *(tri[near, k][None] for k in range(3)))
    cost = far + added(near)
    k = cost.argmin(1)
    row = np.arange(len(p))
    return near[k], share[row, k], far[row, k]


def nearest(pool, p, tri, n=None, facing=None, limb=None, limbs=None):
    """For each point the triangle it belongs to, its shares of the corners and how far it is."""
    span = np.ptp(p, axis=0).max() + 1e-9
    cell = ((p - p.min(0)) / span * 31).astype(int)
    order = np.argsort(sum(((cell[:, k] >> b) & 1) << (3 * b + k) for b in range(5) for k in range(3)), kind='stable')
    most = (SIDE if n is not None else 0) + (LIMB if limb is not None else 0)
    cut = [order[i:i + BLOCK] for i in range(0, len(order), BLOCK)]
    take = lambda x, i: None if x is None else x[i]
    jobs = ((p[i], take(n, i), take(limb, i), tri, facing, limbs, most) for i in cut)
    out = [np.zeros(len(p), int), np.zeros((len(p), 3)), np.zeros(len(p))]
    for i, found in zip(cut, pool.imap(_block, jobs, chunksize=4)):
        for whole, own in zip(out, found):
            whole[i] = own
    return out[0], out[1], np.sqrt(out[2])


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def patches(tris, level):
    """The triangles that hang together, by number: paint runs on without a break in each. A hard edge alone parts nothing, since a direction
    between two others looks like something, and paint between two places on the sheet does not."""
    _, same = np.unique(np.c_[level['pos'].round(4), level['uv'].round(5)], axis=0, return_inverse=True)
    tris = same.reshape(-1)[tris]
    own = np.arange(tris.max() + 1)
    while True:
        low = own[tris].min(1)
        new = own.copy()
        for k in range(3):
            np.minimum.at(new, tris[:, k], low)
        new = new[new]
        if (new == own).all():
            return own[tris[:, 0]]
        own = new


def dense(level, bones):
    out = np.zeros((len(level['pos']), bones))
    np.add.at(out, (np.arange(len(out))[:, None], level['bones']), level['weights'])
    return out


def four(shares):
    """The four largest shares of each row, adding up to 1."""
    k = np.argsort(-shares, 1, kind='stable')[:, :4]
    if k.shape[1] < 4:
        k = np.pad(k, ((0, 0), (0, 4 - k.shape[1])))
    top = np.take_along_axis(shares, k, 1)
    top[:, 1:][k[:, 1:] == k[:, :1]] = 0
    return k, top / top.sum(1, keepdims=True)


KEYS = ('pos', 'normal', 'open', 'uv', 'extra', 'bones', 'weights')


def mixed(level, held, tris, tri, share):
    """The corner that the surface of a level has at each place."""
    at = tris[tri]
    mix = lambda v: np.einsum('nk,nk...->n...', share, v[at])
    out = {k: mix(np.asarray(level[k], float)) for k in ('pos', 'normal', 'open', 'uv', 'extra')}
    flat = np.linalg.norm(out['normal'], axis=1) < 0.1  # Between two faces that look apart.
    out['normal'][flat] = level['normal'][at[flat, 0]]
    out['normal'] = unit(out['normal'])
    out['extra'] = out['extra'].round()
    out['open'], out['uv'] = out['open'].clip(0, 1), out['uv'].clip(0, 1)
    out['bones'], out['weights'] = four(mix(held))
    return out


def _few(job):
    p, tris, label, meshes = job
    label, left = label.copy(), np.ones(len(tris), bool)
    while left.any():
        which, count = np.unique(label[left], return_counts=True)
        best = which[count.argmax()]
        mesh = meshes[best]
        near = ((p > mesh.min((0, 1)) - BORDER) & (p < mesh.max((0, 1)) + BORDER)).all(1)
        near &= np.bincount(tris[left].reshape(-1), minlength=len(p)) > 0
        close, here = np.zeros(len(p), bool), np.nonzero(near)[0]
        for i in range(0, len(here), 256):
            far = on_triangles(p[here[i:i + 256], None], *(mesh[:, k][None] for k in range(3)))[1]
            close[here[i:i + 256]] = far.min(1) < BORDER ** 2
        taken = left & (close[tris].all(1) | (label == best))
        label[taken] = best
        left &= ~taken
    return label


def few(pool, place, tris, parts, label, these, tri, patch):
    """The patches of the other mesh that each triangle takes its paint from, as few to a part as lie near enough."""
    out, jobs, rows = label.copy(), [], []
    order = np.argsort(parts, kind='stable')
    order = order[these[order]]
    for own in np.split(order, np.nonzero(np.diff(parts[order]))[0] + 1):
        seen = np.unique(label[own]) if len(own) else []
        if len(seen) > 1:
            corners, index = np.unique(tris[own], return_inverse=True)
            jobs.append((place[corners], index.reshape(-1, 3), label[own], {k: tri[patch == k] for k in seen}))
            rows.append(own)
    for own, found in zip(rows, pool.imap(_few, jobs, chunksize=4)):
        out[own] = found
    return out


def lay(pool, one, held, other, other_held):
    """Where the corners of one mesh lie on the other. Gives back the mesh with its corners split, and the places."""
    tris, others = one['tris'], other['tris']
    tri = other['pos'][others].astype(float)
    facing, limbs = unit(other['normal'][others].mean(1)), other_held[others].max(1) > 0.2
    patch = patches(others, other)
    # Corners in one place go to one place, whatever their paint, or the mesh would open there.
    _, weld = np.unique(np.c_[one['pos'].round(4), held.argmax(1)], axis=0, return_inverse=True)
    weld = weld.reshape(-1)
    first = np.unique(weld, return_index=True)[1]
    faces = np.zeros((len(first), 3))
    np.add.at(faces, weld, one['normal'])
    t, s, _ = nearest(pool, one['pos'][first].astype(float), tri, unit(faces), facing, held[first].argmax(1), limbs)
    t, s = t[weld], s[weld]
    place = mixed(other, other_held, others, t, s)
    # The patch of paint that each triangle lies on.
    turned, limb = unit(one['normal'][tris].mean(1)), held[tris].sum(1).argmax(1)
    p = place['pos'][tris]
    # Most lie on one triangle whole.
    own, wide = t[tris[:, 0]].copy(), np.nonzero((t[tris] != t[tris[:, :1]]).any(1))[0]
    apart = np.zeros(len(tris), bool)
    if len(wide):
        p = p[wide]
        own[wide] = nearest(pool, p.mean(1), tri, turned[wide], facing, limb[wide], limbs)[0]
        # One that spans two parts: the middles of its sides lie off the surface.
        test = np.concatenate([p.mean(1), *((p[:, k] + p[:, (k + 1) % 3]) / 2 for k in range(3))])
        apart[wide] = nearest(pool, test, tri)[2].reshape(4, -1).max(0) > STRETCH
    # Those of one part that start as points near each other share the point.
    lone, parts = np.nonzero(apart)[0], patches(tris, one)
    spot, middle = np.zeros(len(tris), int), one['pos'][tris[lone]].mean(1).astype(float)
    if len(lone):
        spot[lone] = np.unique(np.c_[parts[lone], np.floor(middle / CELL)], axis=0, return_inverse=True)[1].reshape(-1)
    label = few(pool, place['pos'], tris, parts, patch[own], ~apart, tri, patch)
    # A corner for each patch it lies on, and for each such point.
    alone_by = np.repeat(-1 - spot, 3)
    pairs = np.c_[tris.reshape(-1), np.where(np.repeat(apart, 3), alone_by, np.repeat(label, 3))]
    pairs, index = np.unique(pairs, axis=0, return_inverse=True)
    corner, on = pairs.T
    out = {k: one[k][corner] for k in KEYS} | {'tris': index.reshape(-1, 3)}
    there = {k: place[k][corner] for k in KEYS}
    alone = on < 0
    if alone.any():
        count = np.bincount(spot[lone])
        whole = np.stack([np.bincount(spot[lone], middle[:, k]) for k in range(3)], 1) / count[:, None]
        # On the side of thin cloth that these triangles look out from, or they would take the look of the other one.
        faces, hangs = np.zeros((len(count), 3)), np.zeros((len(count), held.shape[1]))
        np.add.at(faces, spot[lone], turned[lone])
        np.add.at(hangs, spot[lone], held[one['tris'][lone]].sum(1))
        point = mixed(other, other_held, others, *nearest(pool, whole, tri, unit(faces), facing, hangs.argmax(1), limbs)[:2])
        for k in KEYS:
            there[k][alone] = point[k][-1 - on[alone]]
    # Paint and direction come from its own patch, also where the nearest place is on another.
    strange = np.nonzero(~alone & (patch[t[corner]] != on))[0]
    for part in np.unique(on[strange]):
        here, only = strange[on[strange] == part], np.nonzero(patch == part)[0]
        found = [on_triangles(there['pos'][here[i:i + 256], None], *(tri[only, k][None] for k in range(3))) for i in range(0, len(here), 256)]
        k = np.concatenate([far.argmin(1) for _, far in found])
        share = np.concatenate([share[np.arange(len(share)), far.argmin(1)] for share, far in found])
        look = mixed(other, other_held, others, only[k], share)
        for key in ('normal', 'open', 'uv', 'extra'):
            there[key][here] = look[key]
    # At a hard edge two faces meet in one place. Each side starts with the light on its own, but both go the same way in.
    there['in'] = unit(there['normal'])
    turned = np.nonzero(~alone & ((unit(there['normal']) * unit(out['normal'])).sum(1) < 0.8))[0]
    if len(turned):
        at, look = there['pos'][turned], unit(out['normal'][turned].astype(float))
        near, share, far = nearest(pool, at, tri, look, facing, held[corner[turned]].argmax(1), limbs)
        own = mixed(other, other_held, others, near, share)
        better = (far < EDGE) & ((own['normal'] * look).sum(1) > (unit(there['normal'][turned]) * look).sum(1))
        for key in ('normal', 'open'):
            there[key][turned[better]] = own[key][better]
    return out, there, int(apart.sum()), (place, t, s, corner, alone)


def _through(job):
    p, way, tri = job
    low, high = np.minimum(p, p + way * DEEP / THICK).min(0), np.maximum(p, p + way * DEEP / THICK).max(0)
    a, b, c = tri[((tri.min(1) <= high) & (tri.max(1) >= low)).all(1)].transpose(1, 0, 2)
    out = np.full(len(p), np.inf)
    if len(a):
        # Where the line from each place along its way meets each triangle.
        across = np.cross(way[:, None], (c - a)[None])
        whole = np.einsum('td,ntd->nt', b - a, across)
        by = 1 / np.where(abs(whole) < 1e-9, np.inf, whole)
        off = p[:, None] - a[None]
        u, turned = np.einsum('ntd,ntd->nt', off, across) * by, np.cross(off, (b - a)[None])
        v, far = np.einsum('nd,ntd->nt', way, turned) * by, np.einsum('td,ntd->nt', c - a, turned) * by
        met = (by != 0) & (u >= 0) & (v >= 0) & (u + v <= 1) & (far > 0.02)
        out = np.where(met, far, np.inf).min(1)
    return out


def thick(pool, p, inward, tri):
    """How far it is from each place to the other side, up to DEEP / THICK."""
    order = np.lexsort((p * 1.).round(0).T)
    cut = [order[i:i + BLOCK] for i in range(0, len(order), BLOCK)]
    out = np.zeros(len(p))
    for i, found in zip(cut, pool.imap(_through, ((p[i], inward[i], tri) for i in cut), chunksize=4)):
        out[i] = found
    return out


def hide(pool, fine, coarse, on, there):
    """How far each corner of the coarser mesh has to go in at the end, beyond its goal, to lie under all of the finer one. Every finer
    corner knows its place on the coarser mesh. Also how many of them it lay over before, and lies over after."""
    (_, t, s, _, _), place = on, there[0]
    at = coarse['tris'][t]
    where, inward = place['pos'] - UNDER * place['normal'], -place['normal']
    most = np.minimum(THICK * thick(pool, place['pos'], inward, fine['pos'][fine['tris']].astype(float)), DEEP)
    depth = np.zeros(len(where))

    def lies():
        spot = np.einsum('nk,nkd->nd', s, (where + depth[:, None] * inward)[at])
        by = ((spot - fine['pos']) * fine['normal']).sum(1)
        along = np.einsum('nk,nkd,nd->n', s, -inward[at], fine['normal']) > 0.3
        return np.where(along & (np.linalg.norm(spot - fine['pos'], axis=1) < 1.5), by, -1.)

    first = lies()
    for _ in range(8):
        need = lies() + UNDER
        more = np.zeros(len(where))
        for k in range(3):
            held = (need > 0.005) & (s[:, k] > 0.05)
            np.maximum.at(more, at[held, k], need[held])
        depth = np.minimum(depth + more, most)
    return depth, [int((first > 0).sum()), int((lies() > 0).sum())]


def meeting(pos):
    """The number of the place that each corner is in."""
    return np.unique(np.asarray(pos).round(3), axis=0, return_inverse=True)[1].reshape(-1)


def most_at(places, value):
    """For each corner the most that any in its place has."""
    out = np.zeros(places.max() + 1)
    np.maximum.at(out, places, value)
    return out[places]


def grow(fine, coarse, bones):
    """The finer mesh and then its underlay as one level, whose last `under` triangles are the underlay, the starts of its corners (another
    level with as many, and `late`, 1 for one that starts or ends in a point or meets one that does), and what was done. The levels are as pack.py has them."""
    fine, coarse = ({k: np.asarray(l[k] if k in l else np.zeros((len(l['pos']), 4))) for k in KEYS} | {'tris': np.asarray(l['tris'], int)} for l in (fine, coarse))
    fh, ch = dense(fine, bones), dense(coarse, bones)
    with Pool(4) as pool:
        own, start, points, on = lay(pool, fine, fh, coarse, ch)
        under, goal, points2, there = lay(pool, coarse, ch, fine, fh)
        depth, over = hide(pool, fine, coarse, on, there)
    depth = most_at(meeting(coarse['pos']), depth)
    for hidden in (start, goal):
        hidden['pos'] = hidden['pos'] - UNDER * hidden['in']
    place, _, _, corner, alone = there
    goal['pos'] = goal['pos'] - np.where(alone, 0., depth[corner])[:, None] * place['normal'][corner]
    # Such corners take their own time (`growth_of_unit` in models.wgsl), and so do all that meet them. Else the copy that shows would open
    # there, and the contact shade makes a dark dot of the depth behind so small a gap.
    start['late'], under_late = (most_at(meeting(l['pos']), a.astype(float)) for l, a in ((own, on[4]), (under, alone)))
    n = len(own['pos'])
    level = {k: np.concatenate([own[k], goal[k]]) for k in KEYS} | {'tris': np.concatenate([own['tris'], n + under['tris']]), 'under': len(under['tris'])}
    start = {k: np.concatenate([start[k], under[k]]) for k in KEYS} | {'late': np.concatenate([start['late'], under_late])}
    done = {'triangles': [len(fine['tris']), len(under['tris'])], 'corners': [len(fine['pos']), n, len(under['pos'])], 'points': [points, points2], 'over': over}
    return level, start, done
