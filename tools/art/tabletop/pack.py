"""Pack solid models for the tabletop map, in the one layout crates/render/src/board/pack.rs reads.

A level is a dict of numpy arrays, finest level first:
  pos (n,3), normal (n,3)  map units: x east, y south, z up, the foot at 0, a hex 36 from middle to corner
  open (n,)                1 under open sky, 0 fully shut in
  uv (n,2)                 0,0 at the picture's top left; leave a few pixels of bleed round each patch
  tris (m,3)               counter-clockwise seen from outside, as in a .glb
  extra (n,4), optional    bytes: share of the owner's colour, gloss, share of the land's own colour, then 255 where the
                           land shows through the picture as its fourth channel says, else 0
  bones, weights (n,4)     only in a pack that bends: bone numbers, and shares that add up to 1
`pos` is the mesh before posing. A pack that bends brings `poses`, (rows, bones, 3, 4). Each row takes a mesh corner
straight to its place. Row 0 is the resting pose.
A pack with parts that move brings `poses` and `round`, the seconds they take together. It has no bones: the last byte of a
corner's `extra` is its part, 0 for none, with 128 more on what is gone once a work is pillaged. The last row is the first again."""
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


def pack(out_dir, models, paint, lossy=None, poses=None, round_=None, beside=None, **more):
    """Write one pack. `lossy` is a WebP quality, for a sheet too large to keep exact. `beside` is more files, bytes by
    name, and `more` joins the manifest."""
    out = Path(out_dir)
    clear = {'exact': True} if paint.mode == 'RGBA' else {}
    paint = paint if clear else paint.convert('RGB')
    files, listed = {'mesh.v': bytearray(), 'mesh.i': bytearray(), **(beside or {})}, {}
    if poses is not None:
        poses = np.asarray(poses, '<f4')
        check(poses.ndim == 4 and poses.shape[2:] == (3, 4) and np.isfinite(poses).all(), 'poses are not rows of 3 by 4')
        check(len(poses) > 0, 'missing resting pose')
        files |= {'poses.f32': poses.tobytes()} | ({} if round_ else {'skin.v': bytearray()})
        if round_:
            check(abs(poses[0] - np.eye(3, 4)).max() < 1e-4, 'parts must start in the mesh pose')
            check(abs(poses[-1] - poses[0]).max() < 1e-4 and 2 < len(poses) <= 256, 'the parts do not come round')
            more['round'] = round_
        more |= {'bones': poses.shape[1], 'poses': poses.shape[0]}
    for name, levels in models.items():
        rows = []
        for level in levels:
            v, i, corner_count, index_count = corners(name, level)
            rows.append({'corners': [len(files['mesh.v']) // 24, corner_count],
                         'indices': [len(files['mesh.i']) // 2, index_count]})
            files['mesh.v'] += v
            files['mesh.i'] += i
            if 'skin.v' in files:
                files['skin.v'] += skin(name, level, poses.shape[1])
        check(all(a['indices'][1] > b['indices'][1] for a, b in zip(rows, rows[1:])), f'{name}: finest level first')
        every = np.concatenate([np.asarray(level['pos'], float) for level in levels])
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
        **more, 'format': 1, 'paint': {'size': list(paint.size), 'quality': lossy}, 'models': listed,
        'sha256': {f: hashlib.sha256((out / f).read_bytes()).hexdigest() for f in (*files, 'paint.webp')},
    }
    (out / 'manifest.json').write_text(json.dumps(manifest, sort_keys=True) + '\n')
    print(out, {f: (out / f).stat().st_size for f in manifest['sha256']},
          {k: [r['indices'][1] // 3 for r in m['levels']] for k, m in listed.items()})
