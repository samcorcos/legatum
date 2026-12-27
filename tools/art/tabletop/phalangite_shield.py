"""Seat the Phalangite's shield on his forearm, clear of his pike.

    python3 tools/art/tabletop/phalangite_shield.py             write the pack's mesh.v and its hash
    python3 tools/art/tabletop/phalangite_shield.py --verify    make it again, compare, and measure it in every pose

It needs NumPy and the repository's history: it starts from the pack as first shipped, so a second run changes nothing more.
Only the places of the shield's own corners change. Every other byte of the pack stays."""
import hashlib, json, subprocess, sys
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parents[3]
PACK = 'assets/tabletop/unit-phalangite'
SOURCE = 'db42803e11116f4ed74a2ba2ae29102f2fbd2680'
CORNER = np.dtype([('p', '<f4', 3), ('n', 'i1', 4), ('uv', '<u2', 2), ('extra', 'u1', 4)])
FOREARM, PIKE, SHIELD = 8, 19, 20

MIDDLE = np.array([-.37, 6.37, 26.43])  # Of the shield as shipped. All three levels turn about the same point.
SIZE, SHIFT = .9, np.array([2.66, -0.57, -0.68])  # Up his forearm, away from the pike and short of the thigh he strikes over.


def source(name):
    return subprocess.check_output(['git', 'show', f'{SOURCE}:{PACK}/{name}'], cwd=ROOT)


def seated(mesh, bone):
    mesh = mesh.copy()
    on = bone == SHIELD
    mesh['p'][on] = (mesh['p'][on] - MIDDLE) * SIZE + MIDDLE + SHIFT
    return mesh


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
    manifest = json.loads(source('manifest.json'))
    shipped = np.frombuffer(source('mesh.v'), CORNER)
    skin = np.frombuffer(source('skin.v'), 'u1').reshape(-1, 8)
    bone = skin[np.arange(len(skin)), skin[:, 4:].argmax(1)]
    if not (skin[bone == SHIELD, 4:].max(1) == 255).all():
        raise SystemExit('the shield is not one stiff piece')
    mesh = seated(shipped, bone)
    folder = ROOT / PACK
    if '--verify' not in sys.argv:
        (folder / 'mesh.v').write_bytes(mesh.tobytes())
        now = json.loads((folder / 'manifest.json').read_text())
        now['sha256']['mesh.v'] = hashlib.sha256(mesh.tobytes()).hexdigest()
        (folder / 'manifest.json').write_text(json.dumps(now, sort_keys=True) + '\n')
        return
    now = json.loads((folder / 'manifest.json').read_text())
    if (folder / 'mesh.v').read_bytes() != mesh.tobytes() or any(
            hashlib.sha256((folder / f).read_bytes()).hexdigest() != h for f, h in now['sha256'].items()):
        raise SystemExit('the pack is not what this script makes')
    # The pack's own poses, so that a later clip is measured too.
    poses = np.frombuffer((folder / 'poses.f32').read_bytes(), '<f4').reshape(-1, now['bones'], 3, 4).astype(float)
    moves = list(stances(now, poses))
    indices = np.frombuffer(source('mesh.i'), '<u2')
    for i, level in enumerate(manifest['models']['phalangite']['levels']):
        (a, n), (b, m) = level['corners'], level['indices']
        part, faces = slice(a, a + n), indices[b:b + m].reshape(-1, 3)
        old, new = (measure(v[part], faces, bone[part], moves) for v in (shipped, mesh))
        print(f'level {i}, {len(moves)} stances: pike through the shield in {(old[0] < 0).sum()} before, {(new[0] < 0).sum()} now; '
              f'least room {old[0].min():.2f} before, {new[0].min():.2f} now; '
              f'forearm to shield at most {old[1].max():.2f} before, {new[1].max():.2f} now')
        if new[0].min() < 1 or new[1].max() > .76:  # No level farther from the arm than the finest was as shipped.
            raise SystemExit('the shield touches the pike or has left the arm')


if __name__ == '__main__':
    main()
