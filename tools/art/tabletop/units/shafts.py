"""Measure that no spear, pike or pilum runs through the man who holds it, his shield or his stone, in every pose of every clip.

    python3 tools/art/tabletop/units/shafts.py [unit ...] [--packs assets/tabletop] [--list]

It needs NumPy. It reads the packs as they are shipped: the weapon from butt to tip, as thick as its wood, against every triangle of the
finest copy. Only what the hand hides is let off: the hands themselves, and HAND units of the shaft on each side of a grip.
It fails on any contact that KNOWN does not list. Run it after any change to a clip, a weapon or a shape in spears.py."""
import argparse
import json
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[4]
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
# Every soldier with a long weapon.
UNITS = [
    'foot', 'spartan-hoplite', 'phalangite', 'legionary', 'barbarian-spearman', 'peltast', 'gaesatae', 'eagle-warrior', 'pikeman',
    'reislaufer', 'tagmatic-soldier', 'scout', 'warakaq', 'archer', 'barbarian-archer', 'composite-archer', 'crossbowman', 'arquebusier',
    'musketman', 'rifleman', 'infantry', 'trench-infantry',
]
# Contacts found before: (bone of the weapon, clip, part, the rows, why it stays). Rows are looked at in halves, and '3-5 8' is 3, 3.5, 4,
# 4.5, 5 and 8. Any other row or part is new, and the check fails. A contact is a FAULT when a player can see it at 1.25x or 2.4x at normal
# speed, and it then waits for its fix. The others were judged harmless on pictures at 2.4x from all six sides.
FAULT = 'a fault that shows, to be fixed'
BUTT = 'the butt of the stock is held into the shoulder or the armpit, as it should be'
HAIR = 'lasts a few hundredths of a second and does not show'
LIES = 'the bow lies on him where he fell, and only its edge dips in'
STANDS = 'the foot of it stands on the ground'
KNOWN = {
    'foot': [
        (19, 'march', 'base', '0-4 6.5-7.5 16-17.5 18.5-19', FAULT),
    ],
    'reislaufer': [
        (19, 'march', 'base', '0-5 19.5-22 23.5-29.5', FAULT),
    ],
    'scout': [
        (20, 'hit', 'base', '8-13', STANDS),
        (20, 'strike', 'cloak', '17-18.5 21.5-40.5', FAULT),
        (20, 'strike', 'forearm r', '14-16.5 43-44', 'beside the grip'),
        (20, 'strike', 'pack', '16.5-17.5 19-19.5 31 32-46.5', FAULT),
        (20, 'strike', 'spine_01', '33.5-35.5', FAULT),
        (20, 'strike', 'spine_03', '19.5-22 30.5-35.5', FAULT),
        (20, 'strike', 'upper arm r', '15-17.5 21.5 22.5-26', 'under the hat and the cloak'),
    ],
    'warakaq': [
        (19, 'fall', 'base', '26.5-39.5', 'a thin cord in the grass'),
        (19, 'fall', 'forearm r', '25-25.5', HAIR),
        (19, 'fall', 'upper arm r', '25-25.5', HAIR),
        (19, 'strike', 'pelvis', '48-55', 'the cords hang against his kilt, behind the bag'),
        (21, 'fall', 'base', '27-39.5', 'a thin cord in the grass'),
        (21, 'fall', 'forearm r', '25.5', HAIR),
        (21, 'fall', 'upper arm r', '25.5', HAIR),
    ],
    'archer': [
        (19, 'fall', 'forearm l', '27.5-39.5', LIES),
        (20, 'fall', 'upper arm l', '26.5-39.5', LIES),
    ],
    'barbarian-archer': [
        (19, 'fall', 'forearm l', '28-33 35-39.5', LIES),
        (19, 'fall', 'pelvis', '31', LIES),
        (19, 'march', 'forearm l', '15-32', 'the bow is carried along the forearm, and only its edge dips in'),
        (21, 'fall', 'shin l', '26-27.5', HAIR),
    ],
    'composite-archer': [
        (19, 'fall', 'upper arm l', '33.5-39.5', LIES),
        (20, 'fall', 'spine_02', '32-39.5', LIES),
        (20, 'fall', 'spine_03', '27-29 32.5-33.5 34.5-35.5', LIES),
        (20, 'fall', 'upper arm l', '27-39.5', LIES),
        (21, 'fall', 'shin l', '25-27.5', HAIR),
    ],
    'crossbowman': [
        (19, 'strike', 'cloak', '11.5', HAIR),
        (19, 'strike', 'foot r', '32.5-47.5', 'he draws the bow with his foot in the stirrup'),
    ],
    'arquebusier': [
        (19, 'fall', 'forearm r', '1.5 2.5', HAIR),
        (19, 'strike', 'spine_01', '16.5 45.5', BUTT),
        (19, 'strike', 'spine_02', '16.5-17 43.5-45.5', BUTT),
        (19, 'strike', 'spine_03', '17-43.5', BUTT),
        (19, 'strike', 'upper arm r', '17.5-43.5', BUTT),
    ],
    'musketman': [
        (19, 'strike', 'forearm r', '46-47', HAIR),
        (19, 'strike', 'spine_02', '14', BUTT),
        (19, 'strike', 'spine_03', '14-14.5 35.5-36.5', BUTT),
        (19, 'strike', 'upper arm r', '15-16.5 25-27 33.5-36', BUTT),
        (21, 'strike', 'base', '16-36.5', STANDS),
    ],
    'rifleman': [
        (19, 'strike', 'spine_02', '12.5 33.5', BUTT),
        (19, 'strike', 'spine_03', '13-33', BUTT),
        (19, 'strike', 'upper arm r', '13.5-14 32.5', BUTT),
    ],
    'infantry': [
        (19, 'fall', 'base', '14', HAIR),
    ],
    'trench-infantry': [
        (19, 'fall', 'base', '0-4.5', STANDS),
        (19, 'idle', 'base', '0-23.5', STANDS),
        (19, 'strike', 'base', '0-1 66.5-73.5', STANDS),
        (19, 'strike', 'forearm l', '13-47', 'the left arm lies along the stock'),
        (19, 'strike', 'pelvis', '13-14.5 50.5-52', BUTT),
        (19, 'strike', 'spine_01', '16.5-18.5', BUTT),
        (19, 'strike', 'spine_02', '16.5-21 38.5-40.5', BUTT),
        (19, 'strike', 'spine_03', '16.5-40.5', BUTT),
        (19, 'strike', 'thigh r', '7.5-10', 'the stock passes his coat on the way up'),
    ],
}
PARTS = ['base', 'pelvis', 'spine_01', 'spine_02', 'spine_03', 'neck', 'head', 'upper arm l', 'forearm l', 'hand l', 'thigh l', 'shin l', 'foot l',
         'upper arm r', 'forearm r', 'hand r', 'thigh r', 'shin r', 'foot r', 'weapon', 'shield', 'cloak', 'hem']
WEAPON, HANDS = 19, (9, 15)
# Which bones hold a weapon where it is not the one bone 19, and the other bones of the same weapon.
BOW = (19, 20, 21), (19, 20, 21, 22, 23, 24)  # Grip and two limbs; the string and the arrow.
WEAPONS = {'scout': ((20,), ()), 'musketman': ((19, 21), (19, 21)), 'warakaq': ((19, 21), (19, 21, 22)),
           'archer': BOW, 'barbarian-archer': BOW, 'composite-archer': BOW}
NAMES = {'scout': {19: 'cloak', 21: 'pack'}}
HAND = 1.9  # Along the shaft.
GIRTH = .25  # Five lines are followed: the middle one and four this far out from it, inside the wood.


def part(name, bone):
    return NAMES.get(name, {}).get(bone) or (PARTS[bone] if bone < len(PARTS) else f'bone {bone}')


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


def look(folder, *, weapon=WEAPON, own=(), clips=None):
    """Every crossing: (clip, row, part, how far behind the right hand's grip it lies; ahead is negative). `own` are the other bones of
    the same weapon, such as the string of a bow, which may touch it."""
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
    faces = faces[~np.isin(bone[faces], (weapon, *own, *HANDS)).any(1)]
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
                found.append((clip, i / 2, part(name, bone[faces[k % len(faces), 0]]), round(float((grips[1] or 0) - t[k]), 1)))
    return found


def rows_of(told):
    """The rows a contact in KNOWN names, as a set."""
    runs = [[float(end) for end in run.split('-')] for run in told.split()]
    return {row / 2 for run in runs for row in range(round(2 * run[0]), round(2 * run[-1]) + 1)}


def check(folder):
    """What the weapon goes through, as {(bone, clip, part): rows}: first the contacts KNOWN tells of, then the new ones."""
    name = folder.name.removeprefix('unit-')
    bones, own = WEAPONS.get(name, ((WEAPON,), ()))
    listed = {k[:3]: rows_of(k[3]) for k in KNOWN.get(name, [])}
    known, new = {}, {}
    for bone in bones:
        for clip, row, part, _ in look(folder, weapon=bone, own=own):
            (known if row in listed.get((bone, clip, part), ()) else new).setdefault((bone, clip, part), set()).add(row)
    return known, new


def main():
    a = argparse.ArgumentParser()
    a.add_argument('units', nargs='*')
    a.add_argument('--packs', type=Path, default=ROOT / 'assets/tabletop')
    a.add_argument('--list', action='store_true', help='each row, not only the first and the last')
    a = a.parse_args()
    names, bad = a.units or UNITS, 0
    with ProcessPoolExecutor(4) as workers:
        for name, (known, new) in zip(names, workers.map(check, [a.packs / f'unit-{n}' for n in names])):
            print(f'{name}: ' + ('NEW CONTACTS' if new else 'only known contacts' if known else 'the weapon is clear of him in every pose'))
            for found, word in ((new, 'NEW'), (known, 'known')):
                for (bone, clip, part), rows in sorted(found.items()):
                    why = next((k[4] for k in KNOWN.get(name, []) if k[:3] == (bone, clip, part)), '') if found is known else ''
                    print(f'  {word}: {clip}, {part}, bone {bone}: rows {min(rows)} to {max(rows)}, {len(rows)} poses. {why}'.rstrip())
                    if a.list:
                        print('   ', sorted(rows))
            for k in KNOWN.get(name, []):
                gone = rows_of(k[3]) - known.get(k[:3], set())
                if gone:
                    print(f'  gone, take it off the list: {k[1]}, {k[2]}, bone {k[0]}, rows {sorted(gone)}')
            bad += len(new)
    if bad:
        raise SystemExit('a weapon goes through something it did not go through before')


if __name__ == '__main__':
    main()
