"""Pack solid models for the tabletop map, in the one layout crates/render/src/board/pack.rs reads.

A level is a dict of numpy arrays, finest level first:
  pos (n,3), normal (n,3)  map units: x east, y south, z up, the foot at 0, a hex 36 from middle to corner
  open (n,)                1 under open sky, 0 fully shut in
  uv (n,2)                 0,0 at the picture's top left; leave a few pixels of bleed round each patch
  tris (m,3)               counter-clockwise seen from outside, as in a .glb
  extra (n,4), optional    bytes: share of the owner's colour, gloss, share of the land's own colour, then 255 where the
                           land shows through the picture as its fourth channel says, else 0
  bones, weights (n,4)     only in a pack that bends: bone numbers, and shares that add up to 1
  start, under, optional   in a pack that does not bend but grows out of the pack named by `grows_from`: where each corner starts on
                           the coarser copy (pos, normal, open, uv, extra, and late (n,), 0 to 1), and how many of the last
                           triangles are that copy, drawn only while it grows. `poses_of` works both out by itself.
`pos` is the mesh before posing. A pack that bends brings `poses`, (rows, bones, 3, 4). Each row takes a mesh corner
straight to its place. Row 0 is the resting pose.
A pack with parts that move brings `poses` and `round`, the seconds they take together. It has no bones: the last byte of a
corner's `extra` is its part, 0 for none, with 128 more on what is gone once a work is pillaged. The last row is the first again.

Optional PBR material sheet: declare `"material": {"size": [w, h]}` in `manifest.json` and include a linear RGBA8 `material.webp`
with `R = tangent normal.x`, `G = tangent normal.y`, `B = metallic`, `A = roughness` (keep roughness >= 0.04 so no texel has
alpha 0, and save with `lossless=True, exact=True` so encoders preserve RGB everywhere). Packs without `"material"` use the
unchanged legacy `lit()` shader."""
from pathlib import Path
import hashlib, json
import numpy as np

CORNER = np.dtype([('pos', '<f4', 3), ('normal', 'i1', 3), ('open', 'i1'), ('uv', '<u2', 2), ('extra', 'u1', 4)])
SKIN = np.dtype([('bones', 'u1', 4), ('weights', 'u1', 4)])
assert CORNER.itemsize == 24 and SKIN.itemsize == 8


def check(ok, what):
    if not ok:
        raise ValueError(what)


def board(v):
    """A .glb's place or direction (x east, y up, z south) on the board."""
    return np.asarray(v, float)[:, [0, 2, 1]]


def corners(name, level):
    pos, normal, open_, uv = (np.asarray(level[k], float) for k in ('pos', 'normal', 'open', 'uv'))
    tris = np.asarray(level['tris'], np.int64)
    n = len(pos)
    check(0 < n <= 65536 and len(normal) == len(open_) == len(uv) == n, f'{name}: {n} corners')
    check(len(tris) and tris.min() >= 0 and tris.max() < n, f'{name}: a triangle names a missing corner')
    check(np.isfinite(pos).all() and abs(np.linalg.norm(normal, axis=1) - 1).max() < 0.01, f'{name}: bad normals')
    check(uv.min() >= 0 and uv.max() <= 1 and open_.min() >= 0 and open_.max() <= 1, f'{name}: out of range')
    # x east, y south, z up is a left-handed space: the cross product of an outward triangle points inward there.
    a, b, c = (pos[tris[:, k]] for k in range(3))
    outward = (np.cross(b - a, c - a) * normal[tris].sum(1)).sum(1) <= 0
    check(outward.mean() > 0.9, f'{name}: {(~outward).mean():.0%} of the triangles face inward')
    out = np.zeros(n, CORNER)
    out['pos'], out['normal'] = pos, (normal * 127).round()
    out['open'], out['uv'] = (open_ * 127).round(), (uv * 65535).round()
    out['extra'] = level.get('extra', 0)
    return out.tobytes(), tris.astype('<u2').tobytes(), n, tris.size


def level_of(folder, model, k):
    """One level of a written pack, as a dict again, without the corners that only its growth needs."""
    folder = Path(folder)
    listed = json.loads((folder / 'manifest.json').read_text())['models'][model]['levels'][k]
    (c, n), (i, m) = listed['corners'], listed['indices']
    tris = np.fromfile(folder / 'mesh.i', '<u2')[i:i + m - listed.get('under', 0)].astype(int).reshape(-1, 3)
    v = np.fromfile(folder / 'mesh.v', CORNER)[c:c + n][:tris.max() + 1]
    bent = {}
    if (folder / 'skin.v').exists():
        held = np.fromfile(folder / 'skin.v', SKIN)[c:c + n][:tris.max() + 1]
        bent = {'bones': held['bones'].astype(int), 'weights': held['weights'] / 255.}
    normal = v['normal'] / 127.
    return {'pos': v['pos'].astype(float), 'normal': normal / np.linalg.norm(normal, axis=1, keepdims=True), 'open': v['open'].clip(0) / 127.,
            'uv': v['uv'] / 65535., 'extra': v['extra'].astype(float), **bent, 'tris': tris}


def starts(level, late, under):
    """The last `under` corners are the coarser copy's, which their open sky says by its sign."""
    out = np.zeros(len(level['pos']), CORNER)
    out['pos'], out['normal'] = level['pos'], (level['normal'] * 127).round()
    out['open'], out['uv'] = (level['open'] * 127).round(), (level['uv'] * 65535).round()
    out['open'][len(out) - under:] = -out['open'][len(out) - under:].clip(1)
    out['extra'] = np.c_[np.asarray(level['extra']).round()[:, :3], (late * 255).round()]
    return out.tobytes()


def skin(name, level, bones):
    which, share = np.asarray(level['bones'], np.int64), np.asarray(level['weights'], float)
    check(which.shape == share.shape == (len(level['pos']), 4), f'{name}: four bones to a corner')
    check(which.min() >= 0 and which.max() < bones, f'{name}: a corner names a missing bone')
    check(share.min() >= 0 and abs(share.sum(1) - 1).max() < 0.01, f'{name}: shares that do not add up')
    whole = np.floor(share * 255).astype(int)
    whole[np.arange(len(whole)), share.argmax(1)] += 255 - whole.sum(1)
    out = np.zeros(len(whole), SKIN)
    out['bones'], out['weights'] = which, whole
    return out.tobytes()


def include_rest(models, mesh, skin, rest):
    """Keep the original bounds and include every level as it stands in row zero."""
    if not np.any(rest != np.eye(3, 4)):
        return
    points = np.frombuffer(mesh, CORNER)['pos']
    links = np.frombuffer(skin, SKIN)
    for model in models.values():
        for level in model['levels']:
            first, count = level['corners']
            v, link = points[first:first + count], links[first:first + count]
            m = np.einsum('ij,ijkl->ikl', link['weights'] / 255., rest[link['bones']])
            x, y, z = (np.einsum('ijk,ik->ij', m[:, :, :3], v) + m[:, :, 3]).T
            model['radius'] = max(model['radius'], round(float(np.hypot(x, y).max()), 3))
            model['high'] = max(model['high'], round(float(z.max()), 3))


def reindex(fine, coarse, indices):
    """Where the coarse copy only drops faces, point its triangles into the fine copy."""
    def rows(data):
        return np.frombuffer(data, 'V24').tolist()
    where = {corner: i for i, corner in enumerate(rows(fine))}
    try:
        table = np.array([where[c] for c in rows(coarse)], '<u2')
    except KeyError:
        return None
    return table[np.frombuffer(indices, '<u2')].tobytes()


def pack(out_dir, models, paint, lossy=None, poses=None, round_=None, beside=None, poses_of=None, light=None, share_corners=False, **more):
    """Write one pack. `lossy` is a WebP quality, for a sheet too large to keep exact. `beside` is more files, bytes by
    name, and `more` joins the manifest. `poses_of` names the unit whose finer copy this is: it brings the same poses, which are
    checked and left to that pack. Its levels grow out of each other, and the last out of that unit's finest one, which this works out
    (grow.py). `light` is that unit's folder. Test the pack with close_check.py."""
    out = Path(out_dir)
    clear = {'exact': True} if paint.mode == 'RGBA' else {}
    paint = paint if clear else paint.convert('RGB')
    files, listed = {'mesh.v': bytearray(), 'mesh.i': bytearray(), **(beside or {})}, {}
    begun, grows = {}, {}
    if poses_of:
        from grow import grow
        light = Path(light or Path(__file__).parents[3] / 'assets/tabletop' / poses_of)
        for name, levels in models.items():
            chain = [*levels, level_of(light, name, 0)]
            made = [grow(fine, coarse, np.shape(poses)[1]) for fine, coarse in zip(chain, chain[1:])]
            print(name, [done for _, _, done in made])
            grows[name], begun[name] = [m[0] for m in made], [m[1] for m in made]
        models = grows
        files |= {'from.v': bytearray(), 'from.s': bytearray()}
        more['grows_from'] = poses_of
    elif 'grows_from' in more:
        check(poses is None, 'what bends grows by poses_of')
        begun = {name: [level['start'] for level in levels] for name, levels in models.items()}
        files['from.v'] = bytearray()
    kept = {}  # Models that are the same to the last byte share one mesh.
    if poses is not None:
        poses = np.asarray(poses, '<f4')
        check(poses.ndim == 4 and poses.shape[2:] == (3, 4) and np.isfinite(poses).all(), 'poses are not rows of 3 by 4')
        check(len(poses) > 0, 'missing resting pose')
        files |= ({} if poses_of else {'poses.f32': poses.tobytes()}) | ({} if round_ else {'skin.v': bytearray()})
        if round_:
            check(abs(poses[0] - np.eye(3, 4)).max() < 1e-4, 'parts must start in the mesh pose')
            check(abs(poses[-1] - poses[0]).max() < 1e-4 and 2 < len(poses) <= 256, 'the parts do not come round')
            more['round'] = round_
        more |= {'bones': poses.shape[1], **({'poses_of': poses_of} if poses_of else {'poses': poses.shape[0]})}
    for name, levels in models.items():
        rows = []
        for k, level in enumerate(levels):
            v, i, corner_count, index_count = corners(name, level)
            held = skin(name, level, poses.shape[1]) if 'skin.v' in files else b''
            first = begun[name][k] if begun else None
            was = (starts(first, first['late'], len(v) // 24 - level['tris'][:len(level['tris']) - level.get('under', 0)].max() - 1), skin(name, first, poses.shape[1]) if poses_of else b'') if begun else ()
            check(not begun or len(was[0]) == len(v), f'{name}: a start for each corner')
            if share_corners and k:
                check(not held and not was, 'shared corners need matching skin and growth data')
                shared = reindex(finest, v, i)
                if shared is not None:
                    rows.append({'corners': rows[0]['corners'], 'indices': [len(files['mesh.i']) // 2, index_count]})
                    files['mesh.i'] += shared
                    continue
            if k == 0:
                finest = v
            if (v, i, held, *was) not in kept:
                kept[v, i, held, *was] = {'corners': [len(files['mesh.v']) // 24, corner_count],
                                    'indices': [len(files['mesh.i']) // 2, index_count]}
                files['mesh.v'] += v
                files['mesh.i'] += i
                if held:
                    files['skin.v'] += held
                if was:
                    kept[v, i, held, *was]['under'] = 3 * level.get('under', 0)
                    files['from.v'] += was[0]
                    if poses_of:
                        files['from.s'] += was[1]
            rows.append(dict(kept[v, i, held, *was]))
        check(all(a['indices'][1] > b['indices'][1] for a, b in zip(rows, rows[1:])), f'{name}: finest level first')
        every = np.concatenate([np.asarray(level['pos'], float)[np.unique(level['tris'][:len(level['tris']) - level.get('under', 0)])] for level in levels])
        listed[name] = {
            'radius': round(float(np.hypot(every[:, 0], every[:, 1]).max()), 3),
            'high': round(float(every[:, 2].max()), 3),
            'levels': rows,
        }
    if poses is not None and not round_:
        include_rest(listed, files['mesh.v'], files['skin.v'], poses[0])
    out.mkdir(parents=True, exist_ok=True)
    for file, data in files.items():
        (out / file).write_bytes(data)
    paint.save(out / 'paint.webp', method=6, **clear, **({'lossless': True} if lossy is None else {'quality': lossy}))
    manifest = {
        **more, 'format': 2 if begun else 1, 'paint': {'size': list(paint.size), 'quality': lossy}, 'models': listed,
        'sha256': {f: hashlib.sha256((out / f).read_bytes()).hexdigest() for f in (*files, 'paint.webp')},
    }
    (out / 'manifest.json').write_text(json.dumps(manifest, sort_keys=True) + '\n')
    print(out, {f: (out / f).stat().st_size for f in manifest['sha256']},
          {k: [r['indices'][1] // 3 for r in m['levels']] for k, m in listed.items()})
