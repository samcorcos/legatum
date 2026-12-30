r"""Measure a hand weapon at 1000 x 600 on the 3D board, without rendering.

    python3 tools/art/tabletop/units/weapon_read.py cavalry --reach .5 \
        --near 6569 11 4 6565 6881 --middle 3871 3 4 3867 3991 --far 2323 3 4 2319 2374

Each level takes the first working ring, ring count and side count of a rider_kit.rod,
then the whole weapon's corner interval [first, end). Indices are local to the level.
Use window() directly with other cross-section indices and a mask for the weapon.
A frame passes if at least half the centreline is a pixel clear of the figure.
All copies use the same camera. At this zoom the game draws the far one.
With --middle also compare widths at the two detail switches, centred on the model.
"""
import argparse
import json
from pathlib import Path

import numpy as np


def project(points, heading, travel, zoom=1.25, ground=4):
    """view.rs at 50 degrees. The attacker starts at screen centre on level ground."""
    depth = 500 / np.tan(np.radians(19.8))
    sn, cs = np.sin(np.radians(50)), np.cos(np.radians(50))
    u, v = np.cos(heading), np.sin(heading)
    left, ahead, z = points.T
    x = left * v + (ahead + travel) * u
    y = -left * u + (ahead + travel) * v
    z = z + ground
    scale = depth / (depth / zoom - y * cs - z * sn)
    return np.column_stack((x * scale, (y * sn - z * cs) * scale))


def clear(samples, triangles):
    """Outside every projected triangle and at least one pixel from every edge."""
    low, high = triangles.min(1) - 1, triangles.max(1) + 1
    nearby = ((high >= samples.min(0)) & (low <= samples.max(0))).all(1)
    i, j = np.nonzero(((samples[:, None] >= low[nearby]) & (samples[:, None] <= high[nearby])).all(2))
    a = triangles[nearby][j]
    edge, offset = np.roll(a, -1, axis=1) - a, samples[i, None] - a
    cross = edge[..., 0] * offset[..., 1] - edge[..., 1] * offset[..., 0]
    inside = (cross.min(1) > 0) | (cross.max(1) < 0)
    t = ((edge * offset).sum(2) / (edge * edge).sum(2).clip(1e-16)).clip(0, 1)
    delta = offset - t[..., None] * edge
    result = np.ones(len(samples), bool)
    result[i[inside | ((delta * delta).sum(2) < 1).any(1)]] = False
    return result


def measure(screen, body, sections):
    """Projected clear share, length and mean width of the working part in pixels."""
    rings = screen[sections]
    line = rings.mean(1)
    d = np.diff(line, axis=0)
    length = np.linalg.norm(d, axis=1)
    if not length.sum():  # Viewed end-on, no working length is visible.
        return 0., 0., 0.
    normal = d[:, ::-1] * [-1, 1] / length[:, None].clip(1e-12)
    t = (np.arange(32) + .5) / 32
    samples = line[:-1, None] + t[:, None] * d[:, None]
    free = clear(samples.reshape(-1, 2), screen[body]).reshape(len(d), -1)
    across = rings[:-1, None] + t[:, None, None] * np.diff(rings, axis=0)[:, None]
    width = np.ptp((across * normal[:, None, None]).sum(3), axis=2)
    return (np.average(free.mean(1), weights=length), length.sum(),
            np.average(width.mean(1), weights=length))


def read(name, level):
    folder = Path('assets/tabletop') / ('unit-' + name)
    info = json.loads((folder / 'manifest.json').read_text())
    model = info['models'][name]['levels'][level]
    a, n = model['corners']
    b, m = model['indices']
    p = np.fromfile(folder / 'mesh.v', '<f4').reshape(-1, 6)[a:a+n, :3]
    h = np.fromfile(folder / 'skin.v', 'u1').reshape(-1, 8)[a:a+n]
    w = np.zeros((n, info['bones']))
    for k in range(4):
        w[np.arange(n), h[:, k]] += h[:, k+4] / 255
    faces = np.fromfile(folder / 'mesh.i', '<u2')[b:b+m].reshape(-1, 3)
    strike = info['clips']['strike']
    rows = np.fromfile(folder / 'poses.f32', '<f4').reshape(-1, info['bones'], 3, 4)
    return np.c_[p, np.ones(n)], w, faces, rows[strike['first']:][:strike['count']].copy()


def rod(mesh, spec):
    """Locate a rod in a pack. Omit the hilt or stock from the outline as well."""
    p = mesh[0]
    start, count, sides, first, end = spec
    sections = start + np.arange(count)[:, None] * (sides + 1) + np.arange(sides)
    if count < 2 or sides < 2 or not (0 <= first <= start < sections.max() < end <= len(p)):
        raise ValueError('working rings must lie within the weapon')
    weapon = np.zeros(len(p), bool)
    weapon[first:end] = True
    return sections, weapon


def window(mesh, sections, weapon, reach, offsets=(-1.5, -.5, .5, 1.5, 2.5), zoom=1.25, ground=4):
    """The 30 fps melee film hits between frames 28 and 29. Also sample exact contact."""
    p, w, faces, rows = mesh
    body = faces[~weapon[faces].any(1) & (w[faces, 0] == 0).all(1)]
    results = []
    for frame in (*offsets, 0):
        dt = frame / 30
        # unitPoses.ts uses a one-second strike. models.rs truncates the blend to a byte.
        step = (.35 + dt) * (len(rows) - 1)
        i = int(step)
        pose = rows[i] + (rows[i+1] - rows[i]) * (int((step - i) * 255) / 255)
        matrices = (w @ pose.reshape(len(pose), 12)).reshape(-1, 3, 4)
        points = np.einsum('ijk,ik->ij', matrices, p)
        # combatFx.ts, 500 ms step, 210 ms out and 100 ms hold.
        travel = 36 * np.sqrt(3) * reach * min(1, 1 + dt / .21)**2
        results.append([measure(project(points, k * np.pi / 3, travel, zoom, ground), body, sections) for k in range(6)])
    return np.array(results).transpose(1, 0, 2)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('unit')
    parser.add_argument('--reach', type=float, choices=(0., .4, .5), required=True, help='stationary, foot or mounted')
    levels = ('near', 'middle', 'far')
    for copy in levels:
        parser.add_argument('--' + copy, type=int, nargs=5, required=copy != 'middle')
    args = parser.parse_args()
    if args.middle:
        # board.rs selects a copy by pixels per map unit at half the model height.
        info = json.loads((Path('assets/tabletop') / ('unit-' + args.unit) / 'manifest.json').read_text())
        centre = info['models'][args.unit]['high'] / 2
    print('level heading    clear % per frame      pass    mean    contact %  length  width (px)')
    switches = []
    for level, name in enumerate(levels):
        spec = getattr(args, name)
        if not spec:
            continue
        mesh = read(args.unit, level)
        rings, weapon = rod(mesh, spec)
        data = window(mesh, rings, weapon, args.reach)
        for heading, values in zip(('E', 'SE', 'SW', 'W', 'NW', 'NE'), data):
            shares = values[:-1, 0]
            share, length, width = values[-1]
            print(f'{name:6} {heading:>3}', *(f'{x:4.0%}' for x in shares),
                  f'  {(shares >= .5).sum()}/5   {shares.mean():5.1%}   {share:8.1%} {length:7.2f} {width:6.2f}')
        if args.middle:
            switches.append([window(mesh, rings, weapon, 0, (), scale, -centre)[:, 0, 2] for scale in (3.4, 1.6)])
    for i, (fine, coarse) in enumerate(zip(switches, switches[1:])):
        print(f'{levels[i+1]} to {levels[i]} width change (px), E to NE:', (fine[i] - coarse[i]).round(3))
