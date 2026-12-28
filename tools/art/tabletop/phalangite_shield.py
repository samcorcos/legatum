"""Measure that the Phalangite's shield sits on his forearm, clear of his pike, in every pose.

    python3 tools/art/tabletop/phalangite_shield.py

It needs NumPy. units/spears.py makes the pack. Its source already has the shield where #3557 seated it: nine tenths of its first
size, and moved up his forearm. Run this after any change to his clips, his pike or his shield."""
import json
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[3]
PACK = ROOT / 'assets/tabletop/unit-phalangite'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
FOREARM, PIKE, SHIELD = 8, 19, 20

def stances(manifest, poses):
    """Every row of every clip, with three steps between each row and the next, as the renderer blends them. Standing and the
    ends of a clip blend towards pose zero; the breath moves shield, arm and pike as one."""
    yield poses[0]
    for name, clip in manifest['clips'].items():
        rows = poses[clip['first']:clip['first'] + clip['count']]
        after = np.roll(rows, -1, 0) if clip.get('loop') else np.r_[rows[1:], rows[-1:]]
        for a, b in zip(rows, after):
            for t in (0, .25, .5, .75):
                yield a * (1 - t) + b * t
            for t in (.33, .67):
                yield a * (1 - t) + poses[0] * t


def measure(mesh, faces, bone, moves):
    """The least room between the pike's surface and the shield, then the widest gap between forearm and shield."""
    faces = faces[(bone[faces] == SHIELD).all(1)]
    n = round((9000 / len(faces)) ** .5)  # Points on each triangle, as close together at every level: about .3 apart.
    share = np.array([(i, j, n - i - j) for i in range(n + 1) for j in range(n + 1 - i)]) / n
    shield = np.unique((share @ mesh['p'][faces].astype(float)).reshape(-1, 3).round(4), axis=0)
    pike, arm = (mesh['p'][bone == b].astype(float) for b in (PIKE, FOREARM))
    middle = pike.mean(0)
    along = (pike - middle) @ np.linalg.svd(pike - middle)[2][0]
    # Rings of corners up the pike, butt or tip first: the shaft tapers from one to the next.
    rings = [pike[np.abs(along - x) < .06] for x in np.unique(along.round(1))]
    rings = [(np.unique(r.round(3), axis=0).mean(0), r) for r in rings]
    rings = [(c, np.linalg.norm(r - c, axis=1).max()) for c, r in rings]
    room, gap = [], []
    for i, pose in enumerate(moves):
        held = lambda b, p: (p @ pose[b, :, :3].T + pose[b, :, 3] - pose[SHIELD, :, 3]) @ np.linalg.inv(pose[SHIELD, :, :3]).T
        at = held(PIKE, np.array([c for c, _ in rings]))
        least = np.inf
        for a, b, (_, ra), (_, rb) in zip(at, at[1:], rings, rings[1:]):
            t = np.clip((shield - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
            least = min(least, (np.linalg.norm(shield - a - t[:, None] * (b - a), axis=1) - ra - t * (rb - ra)).min())
        room.append(least)
        if i % 40 == 0:  # The arm hardly moves in the shield.
            gap.append(np.sqrt(((held(FOREARM, arm)[:, None] - shield[None]) ** 2).sum(-1).min()))
    return np.array(room), np.array(gap)


def main():
    manifest = json.loads((PACK / 'manifest.json').read_text())
    mesh = np.frombuffer((PACK / 'mesh.v').read_bytes(), CORNER)
    indices = np.frombuffer((PACK / 'mesh.i').read_bytes(), '<u2')
    skin = np.frombuffer((PACK / 'skin.v').read_bytes(), 'u1').reshape(-1, 8)
    bone = skin[np.arange(len(skin)), skin[:, 4:].argmax(1)]
    if not (skin[bone == SHIELD, 4:].max(1) == 255).all():
        raise SystemExit('the shield is not one stiff piece')
    poses = np.frombuffer((PACK / 'poses.f32').read_bytes(), '<f4').reshape(-1, manifest['bones'], 3, 4).astype(float)
    moves = list(stances(manifest, poses))
    for i, level in enumerate(manifest['models']['phalangite']['levels']):
        (a, n), (b, m) = level['corners'], level['indices']
        part = slice(a, a + n)
        room, gap = measure(mesh[part], indices[b:b + m].reshape(-1, 3), bone[part], moves)
        print(f'level {i}, {len(moves)} stances: least room for the pike {room.min():.2f}; forearm to shield at most {gap.max():.2f}')
        if room.min() < 1 or gap.max() > .76:  # No level farther from the arm than the finest was as first shipped.
            raise SystemExit('the shield touches the pike or has left the arm')


if __name__ == '__main__':
    main()
