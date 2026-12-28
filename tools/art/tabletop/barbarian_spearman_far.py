"""Build the Barbarian Spearman's coarsest copy anew from the copy above it, so that his pelt, hood and boots stay.

    python3 tools/art/tabletop/barbarian_spearman_far.py             write mesh.v, mesh.i, skin.v and the list
    python3 tools/art/tabletop/barbarian_spearman_far.py --verify    make it again, compare, and measure it

It needs NumPy and the repository's history, and --verify also needs Pillow to read the paint. It starts from the pack at SOURCE, so a second run changes nothing more. The base,
the shield and the spear of the coarsest copy stay as they were, and so does every byte of the finer two, the paint and the poses.

The body starts as all of the middle copy's body that can ever be seen. One corner after another is then pulled onto a neighbour,
always the pull that moves the surface least, summed over several poses. So every corner is one of the middle copy's, with its
weights. A corner whose patch of paint does not reach the neighbour keeps its own paint, so none is ever read across a seam."""
import hashlib
import json
import subprocess
import sys
from multiprocessing import Pool
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
PACK = 'assets/tabletop/unit-barbarian-spearman'
SOURCE = '206565f2f63f47c4cf36f6c3fd3e6213b85f8bbf'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
FILES = ('mesh.v', 'mesh.i', 'skin.v')
STAND, HEAD, SPEAR, SHIELD = 0, 6, 19, 20

ROOM = 20_000  # The most bytes that mesh.v, mesh.i and skin.v may grow by together.
BODY = 300  # Triangles of the body. The base, shield and spear add 235.
ROWS = (0, 7, 19, 31, 43, 58, 70, 85, 100, 125, 140, 156)  # Standing, then through the march, the strike and the fall.
EDGE = 3.  # How much more an open edge, such as the hem, resists than a surface does.
SUN = np.array([-.7305, .3903, .5604])  # light.rs
REST = -.45  # The base's heading while the piece stands: the manifest's `rest`.


def source(name):
    return subprocess.check_output(['git', 'show', f'{SOURCE}:{PACK}/{name}'], cwd=ROOT)


class Copy:
    def __init__(self, read, level):
        listed = next(iter(json.loads(read('manifest.json'))['models'].values()))['levels'][level]
        (a, n), (b, m) = listed['corners'], listed['indices']
        self.v = np.frombuffer(read('mesh.v'), CORNER)[a:a + n]
        self.s = np.frombuffer(read('skin.v'), 'u1').reshape(-1, 2, 4)[a:a + n]
        self.f = np.frombuffer(read('mesh.i'), '<u2')[b:b + m].reshape(-1, 3).astype(int)
        self.bone = self.s[np.arange(n), 0, self.s[:, 1].argmax(1)]
        self.owner = self.bone[self.f[:, 0]]

    def bent(self, pose):
        """Its corners in a pose."""
        m = (pose[self.s[:, 0]] * (self.s[:, 1] / 255.)[..., None, None]).sum(1)
        return (m[..., :3] * self.v['p'].astype(float)[:, None]).sum(2) + m[..., 3]


# Looking at it

def heading(a):
    c, s = np.cos(a), np.sin(a)
    return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1.]])


def eye(lean, turn, rest=REST):
    """Right, down and away on the screen, as view.rs has them, of a piece at rest on its base."""
    lean, turn = np.radians([lean, turn])
    ground, up = np.array([np.sin(turn), -np.cos(turn), 0]), np.array([0, 0, 1.])
    right = np.array([np.cos(turn), np.sin(turn), 0])
    return np.array([right, -ground * np.sin(lean) - up * np.cos(lean), ground * np.cos(lean) - up * np.sin(lean)]) @ heading(rest)


def from_sun(rest):
    right = np.cross(-SUN, [0, 0, 1.])
    right /= np.linalg.norm(right)
    return np.array([right, np.cross(-SUN, right), -SUN]) @ heading(rest)


def cross(a, b):
    return a[..., 0] * b[..., 1] - a[..., 1] * b[..., 0]


def draw(p, faces, view, fine=8, reach=45):
    """Which triangle shows in each pixel, `fine` of them to a map unit, or -1; and how far into it."""
    side = 2 * reach * fine
    q = p @ view.T
    xy, deep = ((q[:, :2] + [reach, reach + 10]) * fine)[faces], q[:, 2][faces]
    lo = np.clip(np.floor(xy.min(1) - .5), 0, side).astype(int)
    size = np.maximum(np.clip(np.ceil(xy.max(1) + .5), 0, side).astype(int) - lo, 0)
    area = cross(xy[:, 1] - xy[:, 0], xy[:, 2] - xy[:, 0])
    size[np.abs(area) < 1e-9] = 0
    many = size.prod(1)
    i = np.repeat(np.arange(len(faces)), many)  # The triangle of every pixel in every triangle's box.
    n = np.arange(len(i)) - np.repeat(np.cumsum(many) - many, many)
    x, y = lo[i, 0] + n % size[i, 0], lo[i, 1] + n // size[i, 0]
    from_a = np.c_[x + .5, y + .5] - xy[i, 0]
    v = cross(from_a, (xy[:, 2] - xy[:, 0])[i]) / area[i]
    w = cross((xy[:, 1] - xy[:, 0])[i], from_a) / area[i]
    at = np.c_[1 - v - w, v, w]
    ok = np.flatnonzero((at >= -1e-9).all(1))
    ok = ok[np.argsort(-(at[ok] * deep[i[ok]]).sum(1), kind='stable')]  # The nearest is written last.
    shown, share = np.full((side, side), -1), np.zeros((side, side, 3))
    shown[y[ok], x[ok]], share[y[ok], x[ok]] = i[ok], at[ok]
    return shown, share


# Making it

def sights(copy, poses):
    """How much of each triangle shows from all round above the ground, over the poses."""
    seen = np.zeros(len(copy.f), int)
    for row in ROWS:
        p = copy.bent(poses[row])
        for lean, turns in ((20, 12), (50, 8), (75, 4)):
            for k in range(turns):
                shown = draw(p, copy.f, eye(lean, 360 * k / turns), fine=4)[0]
                seen += np.bincount(shown[shown >= 0], minlength=len(seen))
    return seen


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def quadric(n, at, weight):
    """Squared distance from the plane through `at`, for each pose."""
    q = np.concatenate([n, -(n * at).sum(-1, keepdims=True)], -1)
    return q[..., :, None] * q[..., None, :] * weight[..., None, None]


def thinned(copy, faces, seen, poses, goal):
    """`faces` of `copy` pulled together until `goal` are left, as rows of (place, paint) corners of `copy`."""
    _, first, place = np.unique(np.c_[copy.v['p'], copy.s.reshape(-1, 8)], axis=0, return_index=True, return_inverse=True)
    place = place.ravel()
    spots = np.stack([copy.bent(poses[row])[first] for row in ROWS], 1)  # place, pose, xyz
    uv = copy.v['uv'].astype(float)
    at, paint = place[faces], faces.copy()  # Of each triangle's corners.
    alive = (at != np.roll(at, 1, 1)).all(1)
    # Places that lie together but hang on different bones, by one number.
    lies = np.unique(copy.v['p'][first], axis=0, return_inverse=True)[1].ravel()

    def one_sheet(some):
        """Both sides of anything thin come to lie together and would flicker. A side is drawn from behind too, so the one that
        shows more stays alone."""
        best = {}
        for t in sorted(some, key=lambda t: (-seen[t], t)):
            if best.setdefault(tuple(sorted(lies[at[t]])), t) != t:
                alive[t] = False

    cost = np.zeros((len(first), len(ROWS), 4, 4))
    corner = spots[at]
    normal = np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0])
    area = np.linalg.norm(normal, axis=-1) / 2
    normal = unit(normal)
    flat = quadric(normal, corner[:, 0], area)
    for k in range(3):
        np.add.at(cost, at[:, k], flat)
    sides = np.sort(np.stack([at, np.roll(at, -1, 1)], -1), -1).reshape(-1, 2)
    kept, back, count = np.unique(sides, axis=0, return_inverse=True, return_counts=True)
    for e in np.flatnonzero(count[back.ravel()] == 1):
        a, b = spots[sides[e, 0]], spots[sides[e, 1]]
        long = np.linalg.norm(b - a, axis=-1)
        across = unit(np.cross(b - a, normal[e // 3]))
        wall = quadric(across, a, EDGE * long ** 2)
        cost[sides[e, 0]] += wall
        cost[sides[e, 1]] += wall

    def pull(u, v):
        """What it costs to pull u onto v, or None if a triangle would turn over."""
        mine = np.flatnonzero(alive & (at == u).any(1))
        stay = mine[~(at[mine] == v).any(1)]
        if len(stay):
            old, new = spots[at[stay]], spots[np.where(at[stay] == u, v, at[stay])]
            one, two = (np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0]) for c in (old, new))
            if ((unit(one) * unit(two)).sum(-1) < .2).any():
                return None
        spot = np.concatenate([spots[v], np.ones((len(ROWS), 1))], 1)
        return float(np.einsum('ki,kij,kj', spot, cost[u] + cost[v], spot)) / len(ROWS)

    asked = {}

    def ask(places):
        near = alive & np.isin(at, list(places)).any(1)
        pairs = {(int(t[i]), int(t[j])) for t in at[near] for i in range(3) for j in range(3) if i != j}
        for pair in [p for p in asked if p[0] in places or p[1] in places]:
            del asked[pair]
        for u, v in sorted(pairs):
            if u in places or v in places:
                worth = pull(u, v)
                if worth is not None:
                    asked[u, v] = round(worth, 6)

    one_sheet(np.flatnonzero(alive))
    ask(set(np.unique(at[alive]).tolist()))
    while alive.sum() > goal:
        u, v = min(asked, key=lambda p: (asked[p], p))
        mine = np.flatnonzero(alive & (at == u).any(1))
        gone = mine[(at[mine] == v).any(1)]
        onto = {int(paint[t][at[t] == u][0]): int(paint[t][at[t] == v][0]) for t in gone}
        same = {tuple(uv[a]): b for a, b in onto.items()}
        alive[gone] = False
        for t in np.setdiff1d(mine, gone):
            k = int(np.flatnonzero(at[t] == u)[0])
            old = paint[t].copy()
            at[t, k] = v
            new = same.get(tuple(uv[old[k]]))
            if new is not None:
                paint[t, k] = new
                turn = [cross(uv[c[1]] - uv[c[0]], uv[c[2]] - uv[c[0]]) for c in (old, paint[t])]
                if turn[0] * turn[1] <= 0:
                    paint[t, k] = old[k]
        cost[v] += cost[u]
        one_sheet(np.flatnonzero(alive & (lies[at] == lies[v]).any(1)))
        ask({u, v} | set(np.unique(at[alive & (at == v).any(1)]).tolist()))
    return first[at[alive]], paint[alive], place


def normals(copy, faces, at, paint, place):
    """For each triangle's corner, the middle copy's own direction and light at that place which suits the triangle best."""
    p, out = copy.v['p'].astype(float), np.zeros(at.shape, int)
    named = np.unique(faces)
    ways = unit(copy.v['n'][:, :3].astype(float))
    where = {}
    for c in np.unique(faces):
        where.setdefault(int(place[c]), []).append(int(c))
    for i, t in enumerate(at):
        flat = unit(np.cross(p[t[2]] - p[t[0]], p[t[1]] - p[t[0]]))  # The pack's axes are left-handed.
        for k in range(3):
            choice = where[int(place[t[k]])]
            out[i, k] = max(choice, key=lambda c: (round(float(copy.v['n'][c, :3] @ flat), 3), c == paint[i, k], -c))
        # A corner that was pulled onto the edge of some cloth may find only the directions of the cloth's other side there. A triangle
        # lit from behind that way takes them from the nearest corners that face as it does.
        if ways[out[i]].sum(0) @ flat <= 0:
            facing = named[ways[named] @ flat > .5]
            for k in np.flatnonzero(ways[out[i]] @ flat <= 0):
                out[i, k] = facing[np.linalg.norm(p[facing] - p[t[k]], axis=1).round(4).argmin()]
    return out


def rebuilt():
    """The three files and the list of the new pack."""
    poses = np.frombuffer(source('poses.f32'), '<f4').reshape(-1, 21, 3, 4).astype(float)
    middle, far = Copy(source, 1), Copy(source, 2)
    seen = sights(middle, poses)
    body = (seen > 0) & ~np.isin(middle.owner, (STAND, SPEAR, SHIELD))
    at, paint, place = thinned(middle, middle.f[body], seen[body], poses, BODY)
    body = middle.f[body]
    ways = normals(middle, body, at, paint, place)

    v = np.empty(at.size, CORNER)
    v['p'], v['uv'], v['extra'] = middle.v['p'][at.ravel()], middle.v['uv'][paint.ravel()], middle.v['extra'][paint.ravel()]
    v['n'] = middle.v['n'][ways.ravel()]
    s = middle.s[at.ravel()]
    keep = far.f[np.isin(far.owner, (STAND, SPEAR, SHIELD))]
    v, s = np.r_[far.v[keep.ravel()], v], np.r_[far.s[keep.ravel()], s]
    rows = np.c_[np.frombuffer(v.tobytes(), 'u1').reshape(-1, CORNER.itemsize), s.reshape(-1, 8)]
    _, first, back = np.unique(rows, axis=0, return_index=True, return_inverse=True)
    order = np.argsort(first)  # In the order in which the triangles name them.
    rank = np.argsort(order)
    v, s, f = v[first[order]], s[first[order]], rank[back.ravel()].astype('<u2')

    listed = json.loads(source('manifest.json'))
    level = next(iter(listed['models'].values()))['levels'][2]
    a, b = level['corners'][0], level['indices'][0]
    level['corners'][1], level['indices'][1] = len(v), len(f)
    files = {'mesh.v': source('mesh.v')[:a * CORNER.itemsize] + v.tobytes(), 'mesh.i': source('mesh.i')[:b * 2] + f.tobytes(),
             'skin.v': source('skin.v')[:a * 8] + s.tobytes()}
    listed['sha256'].update({name: hashlib.sha256(data).hexdigest() for name, data in files.items()})
    files['manifest.json'] = (json.dumps(listed, sort_keys=True) + '\n').encode()
    return files


def flat(copy):
    """How many of its body's triangles lie on another."""
    corners = np.unique(copy.v['p'], axis=0, return_inverse=True)[1].ravel()[copy.f[~np.isin(copy.owner, (STAND, SPEAR, SHIELD))]]
    return len(corners) - len(np.unique(np.sort(corners, 1), axis=0))


def backward(copy, pose=None):
    """How many of its triangles are lit from behind: their corners' directions together run against their winding."""
    p, n = copy.v['p'].astype(float), unit(copy.v['n'][:, :3].astype(float))
    if pose is not None:
        turn = (pose[copy.s[:, 0], :, :3] * (copy.s[:, 1] / 255.)[..., None, None]).sum(1)
        p, n = copy.bent(pose), unit((turn * n[:, None]).sum(2))
    p = p[copy.f]
    return int(((np.cross(p[:, 2] - p[:, 0], p[:, 1] - p[:, 0]) * n[copy.f].sum(1)).sum(1) < 0).sum())


def largest(mask):
    """Pixels in the largest patch."""
    left, most = set(zip(*(k.tolist() for k in np.nonzero(mask)))), 0
    while left:
        edge, size = [left.pop()], 0
        while edge:
            y, x = edge.pop()
            size += 1
            for spot in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if spot in left:
                    left.remove(spot)
                    edge.append(spot)
        most = max(most, size)
    return most


class Judge:
    """Holds a coarsest copy against the middle one, without the base."""

    def __init__(self, middle, far, poses):
        self.copies, self.poses = (middle, far), poses

    def outline(self, row, view, fine=8):
        """Per cent of the middle copy that is missing, and that is outside it; then the largest missing patch in square map units."""
        one, two = (draw(c.bent(self.poses[row]), c.f[c.owner != STAND], view, fine)[0] >= 0 for c in self.copies)
        gone = one & ~two
        return np.array([100 * gone.sum() / one.sum(), 100 * (two & ~one).sum() / one.sum(), largest(gone) / fine ** 2])

    def inside(self, row, view):
        """Per cent of each body that shows a triangle from its inner side."""
        out = []
        for c in self.copies:
            p, f = c.bent(self.poses[row]) @ view.T, c.f[c.owner != STAND]
            shown = draw(c.bent(self.poses[row]), f, view, 6)[0]
            back = cross(p[f[:, 1]] - p[f[:, 0]], p[f[:, 2]] - p[f[:, 0]]) > 0
            out.append(100 * back[shown[shown >= 0]].mean())
        return np.array(out)

    def head(self, sheet, views):
        """The mean brightness, 0 to 255, of the paint that shows on each head."""
        out = []
        for c in self.copies:
            light = []
            for view in views:
                shown, share = draw(c.bent(self.poses[0]), c.f, view)
                on = shown >= 0
                on[on] = c.owner[shown[on]] == HEAD
                at = (c.v['uv'][c.f[shown[on]]] / 65535. * share[on][..., None]).sum(1) * [sheet.shape[1], sheet.shape[0]]
                at = np.minimum(at.astype(int), [sheet.shape[1] - 1, sheet.shape[0] - 1])
                light.append(sheet[at[:, 1], at[:, 0]] @ [.299, .587, .114])
            out.append(np.concatenate(light).mean())
        return np.array(out)


def verify(folder, files):
    listed = json.loads(files['manifest.json'])
    if any((folder / name).read_bytes() != data for name, data in files.items()) or any(
            hashlib.sha256((folder / name).read_bytes()).hexdigest() != h for name, h in listed['sha256'].items()):
        raise SystemExit('the pack is not what this script makes')
    from PIL import Image
    sheet = np.asarray(Image.open(folder / 'paint.webp').convert('RGB')).astype(float)
    poses = np.frombuffer(source('poses.f32'), '<f4').reshape(-1, 21, 3, 4).astype(float)
    read = lambda name: (folder / name).read_bytes()
    middle, turns, passed = Copy(source, 1), (-60, 0, 60), True
    grown = sum(len(files[name]) - len(source(name)) for name in FILES)
    print(f'the three files together: {grown:+} bytes')
    for name, far in (('before', Copy(source, 2)), ('now', Copy(read, 2))):
        judge = Judge(middle, far, poses)
        views = [('rest', 0, t) for t in turns] + [
            (clip, row, t) for clip, c in listed['clips'].items() for row in range(c['first'], c['first'] + c['count']) for t in turns]
        with Pool(4) as pool:
            drawn = pool.starmap(judge.outline, [(row, eye(50, t)) for _, row, t in views], 8)
        rest = np.array(drawn[:len(turns)])
        moving = {clip: np.max([x for x, v in zip(drawn, views) if v[0] == clip], 0) for clip in listed['clips']}
        most, (clip, pose, turn) = max((x[1], v) for x, v in zip(drawn, views))
        shade = np.array([judge.outline(0, from_sun(np.pi * k / 4), 6) for k in range(8)])
        inner = np.mean([judge.inside(row, eye(50, t)) for row in ROWS[::3] for t in turns], 0)
        head = judge.head(sheet, [eye(50, t) for t in (0, 60, 120, 180, 240, 300)])
        print(f'{name}: {len(far.f)} triangles, {len(far.v)} corners, {flat(far)} triangles on another')
        behind = [max(backward(c, poses[row]) for row in range(len(poses))) for c in (middle, far)]
        print(f'  lit from behind: {backward(far)} triangles, at most {behind[1]} in any pose (middle copy {behind[0]})')
        print('  missing, outside (per cent), largest missing patch (square units)')
        for label, row in [*((f'rest, turned {t}', r) for t, r in zip(turns, rest)), *((f'worst in the {k}', r) for k, r in moving.items()),
                           ('shadow, mean of 8 headings', shade.mean(0)), ('shadow, worst', shade.max(0))]:
            print(f'  {label:27}' + ''.join(f'{x:7.1f}' for x in row))
        print(f'  most outside in all {len(views)} views: {most:.5f} per cent, in the {clip}, pose {pose}, turned {turn}')
        print(f'  inner sides in view: middle copy {inner[0]:.1f}, this one {inner[1]:.1f} per cent')
        print(f'  head paint: middle copy {head[0]:.1f}, this one {head[1]:.1f}')
        worst = np.max(list(moving.values()), 0)
        passed = (rest[:, 0] < [9.2, 10, 10]).all() and worst[0] <= 12 and max(rest[:, 1].max(), worst[1]) <= 1 and len(
            far.f) <= 900 and abs(head[1] / head[0] - 1) < .1 and inner[1] < inner[0] + 1 and flat(far) == 0 and backward(
            far) == 0 and grown < ROOM
    if not passed:
        raise SystemExit('the coarsest copy misses a target')


def main():
    folder = ROOT / PACK
    files = rebuilt()
    if '--verify' in sys.argv:
        verify(folder, files)
        return
    for name, data in files.items():
        (folder / name).write_bytes(data)


if __name__ == '__main__':
    main()
