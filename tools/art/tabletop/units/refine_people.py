"""Refine a shipped figure in bind space. For example, run python3 tools/art/tabletop/units/refine_people.py settler."""
import argparse
import hashlib
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.append(str(Path(__file__).resolve().parents[1]))
from pack import pack
import archers
import footman as F
from footman import unit
import close_settler

FIGURES = {'settler': close_settler}


def weld(p):
    return np.unique(p.round(4), axis=0, return_inverse=True)[1].ravel()


def average(values, group):
    total = np.zeros((group.max()+1, values.shape[1]))
    np.add.at(total, group, values)
    return (total / np.bincount(group)[:, None])[group]


def refine(data, faces, target, figure):
    """Split long edges first. All paint islands sharing a physical edge split together."""
    while len(faces) < target-3:
        p = data[:, :3]
        group = weld(p)
        edges = np.stack([faces, np.roll(faces, -1, 1)], 2).reshape(-1, 2)
        key = np.sort(group[edges], 1)
        _, first, index, costs = np.unique(key, axis=0, return_index=True, return_inverse=True, return_counts=True)
        a, b = edges[first].T
        length = np.linalg.norm(p[b]-p[a], axis=1)
        # A finger needs more samples per map unit than a broad piece of fabric.
        bones = data[:, 14:].argmax(1)
        priority = np.select([bones==0, np.isin(bones, [9,15]), bones==6,
                              np.isin(bones, [8,14,11,17])], [0, 3.3, 2.45, 1.38], default=1.)
        figure.priorities(priority, data, bones)
        score = length * np.minimum(priority[a], priority[b])
        order = np.argsort(-score, kind='stable')
        use = order[(np.cumsum(costs[order]) <= target-len(faces)) & (score[order] > .035)]
        if not len(use):
            break
        chosen = np.zeros(len(first), bool)
        chosen[use] = True
        mask = chosen[index.ravel()]
        sides, indices = np.unique(np.sort(edges[mask], 1), axis=0, return_inverse=True)
        mids = np.full(len(edges), -1)
        mids[mask] = len(p)+indices.ravel()
        i, j = sides.T
        mid = (data[i]+data[j])*.5
        # Intersect the two tangent planes approximately. Limit the rounding at creases.
        normal = unit(average(data[:, 3:6], group))
        bend = ((normal[j]-normal[i])*(p[j]-p[i])).sum(1)/8
        if hasattr(figure, 'round_edges'):
            figure.round_edges(bend, mid)
        mid[:, :3] += unit(normal[i]+normal[j])*np.clip(bend, -.074, .105)[:, None]
        mid[:, 3:6] = unit(mid[:, 3:6])
        data = np.vstack([data, mid])
        result = []
        for (a,b,c), (x,y,z) in zip(faces, mids.reshape(-1,3)):
            if x<0 and y<0 and z<0:
                result.append((a,b,c))
            elif min(x,y,z)>=0:
                result.extend([(a,x,z),(b,y,x),(c,z,y),(x,y,z)])
            else:
                while x<0 or z>=0:
                    a,b,c = b,c,a
                    x,y,z = y,z,x
                if y<0:
                    result.extend([(a,x,c),(x,b,c)])
                else:
                    result.extend([(a,x,c),(x,b,y),(x,y,c)])
        faces = np.array(result)
    return data, faces


def surface(data, faces, figure, fine):
    p, normal, uv, extra, weights = (data[:, :3], unit(data[:, 3:6]), data[:, 7:9].copy(),
                                     data[:, 9:13].copy(), data[:, 14:])
    bone = weights.argmax(1)
    group = weld(p)
    offset, gloss = figure.sculpt(p, uv, bone, data[:,13], faces)
    move = average(normal*offset[:, None], group)
    moved = p + move
    # Change normals only by the new relief. Keep smooth normals at the old seams.
    def normals(q):
        a,b,c = q[faces].transpose(1,0,2)
        n = np.zeros_like(q)
        np.add.at(n, faces.ravel(), np.repeat(np.cross(c-a,b-a),3,axis=0))
        return unit(average(n, group))
    normal = unit(normal + (normals(moved)-normals(p))*(.91 if fine else .65))
    extra[:, 1] = np.where(bone==0, extra[:, 1], gloss)
    skin = F.quantised(weights)
    v = np.zeros(len(p), F.CORNER)
    v['p'] = moved
    v['n'][:, :3] = np.rint(normal*127)
    return F.Mesh(v, faces, weights), dict(pos=moved, normal=normal, uv=uv, extra=extra.round(),
                                         tris=faces, bones=skin[:, :4], weights=skin[:, 4:]/255.)


# Several parts on the original sheet share paint. The carving masks below
# distinguish them by their original corner numbers. Detect a changed layout
# before applying those masks. Clip and stance changes remain independent.
def build(name, destination):
    figure = FIGURES[name]
    root = F.ROOT/'assets/tabletop'/('unit-'+name)
    if hashlib.sha256((root/'mesh.i').read_bytes()).hexdigest() != figure.TOPOLOGY:
        raise ValueError(f'Check the {name} part masks against the changed mesh')
    spec = json.loads((root/'manifest.json').read_text())
    row = spec['models'][name]['levels'][0]
    if row['corners'][0] or row['indices'][0]:
        raise ValueError('Expected the finest mesh first')
    count = row['corners'][1]
    v = np.fromfile(root/'mesh.v', F.CORNER, count)
    h = np.fromfile(root/'skin.v', 'u1', 8*count).reshape(-1,8)
    faces = np.fromfile(root/'mesh.i', '<u2', row['indices'][1]).reshape(-1,3).astype(int)
    weights = np.zeros((count, spec['bones']))
    np.add.at(weights, (np.arange(count)[:, None], h[:, :4]), h[:, 4:]/255.)
    data = np.c_[v['p'], v['n']/127., v['uv']/65535., v['extra'], np.arange(count), weights]
    original = Image.open(root/'paint.webp').convert('RGB')
    mesh = archers.Mesh(v,faces,h)
    figure.mark(mesh, data)
    paint = figure.colour(original, mesh, data[:,13])
    mid_count, high_count = figure.TARGETS
    mid = refine(data, faces, mid_count, figure)
    high = refine(*mid, high_count, figure)
    meshes, copies = zip(surface(*high, figure, True), surface(*mid, figure, False))
    figure.swatches(paint)
    for level,copy,fine in zip(meshes,copies,(True,False)):
        attach(level,copy,figure.equipment(mesh,fine))
    F.sky(meshes, [meshes[0]])
    for mesh, copy in zip(meshes, copies):
        copy['open'] = mesh.v['n'][:, 3]/127.
        copy['open'][:count][h[:,0]==0] = v['n'][h[:,0]==0,3]/127.
    poses = np.fromfile(root/'poses.f32','<f4').reshape(-1,spec['bones'],3,4)
    pack(destination, {name:copies}, paint, poses=poses, lossy=90, poses_of=root.name, light=root)


def attach(mesh, copy, parts):
    for part in parts:
        copy['tris'] = np.vstack([copy['tris'],part.f+len(mesh.v)])
        mesh.v = np.concatenate([mesh.v,part.v])
        mesh.w = np.vstack([mesh.w,part.w[:,:mesh.w.shape[1]]])
        skin = F.quantised(part.w)
        for key, rows in [('pos',part.v['p']), ('normal',unit(part.v['n'][:,:3])),
                          ('extra',part.v['extra']), ('uv',part.v['uv']/65535.),
                          ('bones',skin[:,:4]), ('weights',skin[:,4:]/255.)]:
            copy[key] = np.vstack([copy[key],rows])
    mesh.f = copy['tris']


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('name',choices=FIGURES)
    args = parser.parse_args()
    build(args.name, F.ROOT/'assets/tabletop'/('unit-'+args.name+'-close'))
