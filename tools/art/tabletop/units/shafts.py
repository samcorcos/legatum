"""Measure that no spear, pike or pilum runs through the man who holds it, his shield or his stone, in every pose of every clip.

    python3 tools/art/tabletop/units/shafts.py [unit ...] [--packs assets/tabletop] [--list]

It needs NumPy. It reads the packs as they are shipped: the weapon from butt to tip, as thick as its wood, against every triangle of the
finest copy. Only what the hand hides is let off: the hands themselves, and HAND units of the shaft on each side of a grip.
Run it after any change to a clip, a weapon or a shape in spears.py."""
import argparse
import json
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[4]
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
UNITS = ['foot', 'spartan-hoplite', 'phalangite', 'legionary', 'barbarian-spearman']
PARTS = ['base', 'pelvis', 'spine_01', 'spine_02', 'spine_03', 'neck', 'head', 'upper arm l', 'forearm l', 'hand l', 'thigh l', 'shin l', 'foot l',
         'upper arm r', 'forearm r', 'hand r', 'thigh r', 'shin r', 'foot r', 'weapon', 'shield', 'cloak', 'hem']
WEAPON, HANDS = 19, (9, 15)
HAND = 1.9  # Along the shaft.
GIRTH = .25  # Five lines are followed: the middle one and four this far out from it, inside the wood.


def crossings(a, b, tri):
    """Where along a to b (0 to 1) the line goes through each triangle, or NaN."""
    way, e, f = b - a, tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]
    p = np.cross(way, f)
    det = (e * p).sum(1)
    with np.errstate(divide='ignore', invalid='ignore'):
        s = a - tri[:, 0]
        u = (s * p).sum(1) / det
        q = np.cross(s, e)
        v, t = q @ way / det, (f * q).sum(1) / det
        return np.where((np.abs(det) > 1e-9) & (u >= 0) & (v >= 0) & (u + v <= 1) & (t >= 0) & (t <= 1), t, np.nan)


def butt_and_tip(shaft):
    """The two ends of a weapon at rest, from its corners."""
    middle = shaft.mean(0)
    way = np.linalg.svd(shaft - middle, full_matrices=False)[2][0]
    way = way * np.sign(way @ [0, 1, 1])  # Every weapon points up or ahead at rest.
    along = (shaft - middle) @ way
    # Each as the middle of the corners there; a blade or a throwing loop would pull one mean line aside.
    return [shaft[along < along.min() + .3].mean(0), shaft[along > along.max() - .3].mean(0)]


def look(folder, *, weapon=WEAPON, clips=None):
    """Every crossing: (clip, row, part, how far behind the right hand's grip it lies; ahead is negative)."""
    name = folder.name.removeprefix('unit-')
    man = json.loads((folder / 'manifest.json').read_text())
    (a, n), (b, m) = (man['models'][name]['levels'][0][k] for k in ('corners', 'indices'))
    mesh = np.frombuffer((folder / 'mesh.v').read_bytes(), CORNER)['p'][a:a + n].astype(float)
    faces = np.frombuffer((folder / 'mesh.i').read_bytes(), '<u2')[b:b + m].reshape(-1, 3).astype(int)
    skin = np.frombuffer((folder / 'skin.v').read_bytes(), 'u1').reshape(-1, 8)[a:a + n]
    poses = np.frombuffer((folder / 'poses.f32').read_bytes(), '<f4').reshape(-1, man['bones'], 3, 4).astype(float)
    bone = skin[np.arange(n), skin[:, 4:].argmax(1)]
    shaft = mesh[bone == weapon]
    ends = butt_and_tip(shaft)
    way = (ends[1] - ends[0]) / np.linalg.norm(ends[1] - ends[0])
    # A grip is where a hand's finger bones close on the shaft at rest: the shaft's nearest place to the hand's corners.
    grips = [((mesh[bone == h] - ends[0]) @ way)[np.linalg.norm(np.cross(mesh[bone == h] - ends[0], way), axis=1) < 1.4] for h in HANDS]
    grips = [g.mean() if len(g) > 40 else None for g in grips]
    faces = faces[~np.isin(bone[faces], (weapon, *HANDS)).any(1)]
    size, found = np.linalg.norm(ends[1] - ends[0]), []
    for clip, c in man['clips'].items():
        if clips is not None and clip not in clips:
            continue
        rows = poses[c['first']:c['first'] + c['count']]
        after = np.roll(rows, -1, 0) if c.get('loop') else np.r_[rows[1:], rows[-1:]]
        for i in range(2 * len(rows)):
            pose = (rows[i // 2] + after[i // 2]) / 2 if i % 2 else rows[i // 2]
            at = np.einsum('nk,nkij,nj->ni', skin[:, 4:] / 255, pose[skin[:, :4]], np.c_[mesh, np.ones(n)])
            line = [pose[weapon, :, :3] @ e + pose[weapon, :, 3] for e in ends]
            if np.linalg.norm(line[1] - line[0]) < 1e-3 * size:  # Thrown: it is in the air, and drawn apart from him.
                continue
            x = np.cross(line[1] - line[0], [.6, 0, .8])
            x *= GIRTH / np.linalg.norm(x)
            y = np.cross(line[1] - line[0], x) / size
            t = np.concatenate([crossings(line[0] + d, line[1] + d, at[faces]) for d in (0 * x, x, -x, y, -y)]) * size
            # Hands let go in a fall, so only a hand that is still on the shaft hides a piece of it.
            for h, g in zip(HANDS, grips):
                if g is not None:
                    held = mesh[bone == h].mean(0)
                    now, then = pose[h, :, :3] @ held + pose[h, :, 3], pose[weapon, :, :3] @ held + pose[weapon, :, 3]
                    if np.linalg.norm(now - then) < 1.5:
                        t[np.abs(t - g) < HAND] = np.nan
            for k in np.where(np.isfinite(t))[0]:
                found.append((clip, i / 2, PARTS[bone[faces[k % len(faces), 0]]], round(float((grips[1] or 0) - t[k]), 1)))
    return found


def main():
    a = argparse.ArgumentParser()
    a.add_argument('units', nargs='*')
    a.add_argument('--packs', type=Path, default=ROOT / 'assets/tabletop')
    a.add_argument('--list', action='store_true', help='each place, not only how many')
    a = a.parse_args()
    bad = 0
    for name in a.units or UNITS:
        found = look(a.packs / f'unit-{name}')
        bad += len(found)
        print(f'{name}: ' + ('the weapon is clear of him in every pose' if not found else f'{len(found)} crossings'))
        if found:
            for clip, part in sorted({f[::2][:2] for f in found}):
                here = [f for f in found if (f[0], f[2]) == (clip, part)]
                print(f'  {clip}, {part}: rows {min(f[1] for f in here)} to {max(f[1] for f in here)}, {len({f[1] for f in here})} poses, {min(f[3] for f in here)} to {max(f[3] for f in here)} behind the grip')
                if a.list:
                    print('   ', sorted({(f[1], f[3]) for f in here}))
    if bad:
        raise SystemExit('a weapon goes through something')


if __name__ == '__main__':
    main()
