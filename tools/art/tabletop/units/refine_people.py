"""Refine the shipped Settler in bind space. Run with python3 tools/art/tabletop/units/refine_people.py settler."""
import argparse
import hashlib
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

sys.path.append(str(Path(__file__).resolve().parents[1]))
from pack import pack
import archers
import footman as F
from footman import smooth, bump, unit, mix, tone


def weld(p):
    return np.unique(p.round(4), axis=0, return_inverse=True)[1].ravel()


def average(values, group):
    total = np.zeros((group.max()+1, values.shape[1]))
    np.add.at(total, group, values)
    return (total / np.bincount(group)[:, None])[group]


def refine(data, faces, target):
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
        priority[data[:,13]==222] = 1.1
        priority[data[:,13]==1142] = 1.24
        priority[data[:,13]==2837] = 2.27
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
        # Leave the hem and the return of the dark lining together.
        bend *= smooth(mid[:,2],9.6,11.4)
        fold = mid[:,13]==1142
        bend[fold] *= smooth(mid[fold,0],-6.,-4.1)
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


def surface(data, faces, name, fine):
    p, normal, uv, extra, weights = (data[:, :3], unit(data[:, 3:6]), data[:, 7:9].copy(),
                                     data[:, 9:13].copy(), data[:, 14:])
    bone = weights.argmax(1)
    group = weld(p)
    offset, gloss = sculpt(name, p, uv, bone, data[:,13], faces)
    move = average(normal*offset[:, None], group)
    # The return of the lining follows the moving legs. Recess it just
    # inside the gown so it cannot cross a valley between pleats.
    lining = (data[:,13]>=4423)&(data[:,13]<4551)
    move[lining,:2] -= .033*p[lining,:2]*smooth(p[lining,2:3],7,8.5)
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
TOPOLOGY = {
    'settler': 'a955e06ef9aa74726ab7335b890c745b46709ccea32d9a82faaa446328590dd9',
}


def build(name, destination):
    root = F.ROOT/'assets/tabletop'/('unit-'+name)
    if hashlib.sha256((root/'mesh.i').read_bytes()).hexdigest() != TOPOLOGY[name]:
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
    # Several disconnected paint islands belong to each sewn garment.
    for anchor in (222,1142,2389,2837):
        same = mesh.part==mesh.part[anchor]
        same[764:809] = False
        data[same,13] = anchor
    paint = colour(name, shade_original(original, mesh, data[:,13]))
    mid = refine(data, faces, 14700)
    high = refine(*mid, 39300)
    meshes, copies = zip(surface(*high, name, True), surface(*mid, name, False))
    belt_paint(paint)
    for mesh,copy,fine in zip(meshes,copies,(True,False)):
        attach(mesh,copy,belt_parts(fine))
    F.sky(meshes, [meshes[0]])
    for mesh, copy in zip(meshes, copies):
        copy['open'] = mesh.v['n'][:, 3]/127.
        copy['open'][:count][h[:,0]==0] = v['n'][h[:,0]==0,3]/127.
    poses = np.fromfile(root/'poses.f32','<f4').reshape(-1,spec['bones'],3,4)
    pack(destination, {name:copies}, paint, poses=poses, lossy=90, poses_of=root.name, light=root)


def belt_paint(image):
    # Three small leather and brass swatches in the space beside the portrait.
    for left,width,base in [(1728,92,(133,72,37)),(1820,42,(89,44,22)),(1862,20,(207,150,62))]:
        v,u = np.mgrid[0:116,0:width]
        grain = F.noise(211,v.shape,(29,36))-.5
        t = v/116
        light = 1+.17*grain+.14*bump(t,.17,.13)-.31*bump(t,.91,.06)
        colour = tone(base,light)
        if width==92:
            stitches = smooth(np.cos(2*np.pi*u*17/width),-.16,.19)
            colour = mix(colour,(239,182,98),.89*stitches*bump(t,.8,.026))
        image.paste(Image.fromarray(colour.astype('u1')), (left,904))


def belt_parts(fine):
    # Leather loop, little flap pouch, stud, knot and the two free ends.
    # All are carried by the same pelvis as the original belt.
    def strip(points,radii,swatch=0,sides=8,power=2.):
        left,width = [(1728,92),(1820,42),(1862,20)][swatch]
        mesh = F.tube(points,radii,sides if fine else max(4,sides//2),
                      (0,0,width-6,110),{1:1.},look=[0,1,0],gloss=76 if swatch==2 else 23,power=power)
        # Follow the curve of the waist, particularly while she bends.
        x,y,_ = mesh.v['p'].T
        if x.mean() < -1:
            y[:] -= .31+.16*(-x-2.85)
            x[:] = .93*x+.14
            normal = mesh.v["n"][:,:3].astype(float)
            normal[:,0] = (normal[:,0]-.16*normal[:,1])/.93
            mesh.v["n"][:,:3] = np.rint(127*unit(normal))
        else:
            y[:] -= .13
        uv = mesh.v['uv']/65535.*F.SHEET+[left+3,907]
        mesh.v['uv'] = np.rint(uv/[2048,1024]*65535)
        return mesh
    yield strip([(-2.8,3.38,27.75),(-2.84,3.94,27.15),(-2.92,4.35,25.22)],
                [(.42,.12),(.45,.19),(.41,.14)],1)
    yield strip([(-2.9,4.05,26.24),(-2.95,4.41,25.68),(-3.01,4.91,24.07),(-3.02,4.94,23.79)],
                [(.88,.24),(1.24,.49),(1.17,.54),(.87,.41)],0,12,3.6)
    yield strip([(-2.88,4.03,26.35),(-2.9,4.75,26.07),(-2.94,5.21,25.11),(-2.94,5.31,24.92)],
                [(.97,.15),(1.25,.17),(1.09,.12),(.68,.1)],0,10,3.7)
    yield strip([(-2.94,5.31,25.47),(-2.94,5.44,25.29),(-2.94,5.41,25.1)],
                [.085,.207,.079],2,7)
    yield strip([(-.72,4.49,27.74),(-.28,4.91,27.1),(.38,4.95,26.7),(.72,4.42,26.46)],
                [.2,.39,.35,.18],0)
    yield strip([(.56,4.67,27.75),(.19,5.17,27.35),(-.49,5.1,26.76),(-.64,4.56,26.42)],
                [.21,.32,.28,.22],1)
    for sign in (-1,1):
        yield strip([(0,4.86,26.93),(.43*sign,5.18,26.12),(.72*sign,5.34,24.1+.35*sign)],
                    [(.16,.11),(.26,.12),(.22,.08)],0,6,3.8)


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


def portrait(u,v):
    # The Settler face island is turned on the source sheet. Work in the
    # original texel coordinates to keep the lids, nose and lips registered.
    h, side = 1224 + 140*u, 255 + 82*v
    x = side - 284
    eye = abs(x) - 19
    lid = 2.45*np.sqrt(np.maximum(0, 1-(eye/8.2)**2))
    centre = 1282.2 + .043*x + .04*eye
    return h, x, eye, lid, centre


def patch(uv, box):
    x,y,w,h = box
    u,v = ((uv*[1536,1024]-[x,y])/[w,h]).T
    return (u>=-.001)&(v>=-.001)&(u<=1.001)&(v<=1.001),u,v


def folds(u,v,count):
    a = 2*np.pi*u-np.pi
    return count*a + .9*np.sin(2*a+1) + .24*np.sin(3*a+5*v)


def relief(u,v,kind):
    if kind=='portrait':
        h,x,eye,lid,centre = portrait(u,v)
        return (.115*bump(eye,0,9)*bump(h,centre+8,3.8)
                - .085*bump(eye,0,6)*bump(h,centre,3.7)
                + .064*bump(abs(h-centre),lid+.55,1.3)*bump(eye,0,6)
                + .058*bump(abs(x),21,9)*bump(h,1270,6)
                + .135*bump(x,0,4)*bump(h,1264,9)
                + .064*bump(x,0,8)*bump(h,1246,2))
    if kind in ('gown','wrap'):
        a = folds(u,v,12 if kind=='gown' else 10)
        return (.075+.065*v)*np.cos(a) - .042*np.cos(2*a) + .03*bump(v,.958,.012)
    if kind=='sleeve':
        return .065*np.sin(21*v+2.45*np.cos(2*np.pi*u)+.56*np.sin(11*u+7*v)) + .058*np.cos(10*np.pi*u)*v
    if kind=='hand':
        joint = bump(v,.24,.086)+.75*bump(v,.61,.082)
        sinews = .032*np.cos(16*np.pi*u+v)*bump(v,.46,.32)
        return np.where(u>=.5,.049*joint-.019*bump(v,.77,.07),sinews+.047*bump(v,.82,.09))
    if kind=='arm':
        return .044*np.cos(6*np.pi*u+v)*bump(v,.7,.21) + .032*np.sin(np.pi*v)
    if kind=='strap':
        return .025*np.cos(4*np.pi*u)
    return 0.


def brush(rgb,u,v,kind):
    if kind=='portrait':
        h,x,eye,lid,centre = portrait(u,v)
        opening = smooth(abs(h-centre), lid+.35, lid-.45)*smooth(abs(eye),8.4,7.6)
        rgb = mix(rgb,(193,160,119),opening)
        rgb = mix(rgb,(56,34,25),opening*smooth(np.hypot(eye,h-centre),3.7,2.7))
        rgb = mix(rgb,(61,34,22),.93*bump(h,centre+lid,1.11)*smooth(abs(eye),9,7))
        rgb = mix(rgb,(232,183,129),.68*bump(h,centre-lid-1,1)*bump(eye,0,6.6))
        rgb = mix(rgb,(255,223,174),.58*bump(eye,-1,1)*bump(h,centre+.4,.91))
        rgb = mix(rgb,(228,158,121),.34*bump(abs(x),21,9)*bump(h,1268,7))
        rgb = mix(rgb,(106,49,39),.49*bump(h,1248+.018*x*x,.93)*bump(x,0,6))
        return mix(rgb,(237,151,115),.47*bump(h,1246,1.3)*bump(x,0,6))
    if kind in ('gown','wrap','sleeve'):
        a = folds(u,v,12 if kind=='gown' else 10) if kind!='sleeve' else 21*v+2.45*np.cos(2*np.pi*u)+.56*np.sin(11*u+7*v)
        grain = F.noise(61,u.shape,(35,73))-.5
        light = 1+.115*np.cos(a-.52)-.11*bump(np.cos(a),-1,.38)+.079*grain
        if kind=='sleeve':
            light = 1+.57*(light-1)
        edge = bump(v,.949,.008)
        light += .12*bump(v,.966,.009) - .18*edge
        stitch = bump(v,.963,.005)*smooth(np.cos(2*np.pi*59*u),-.2,.2)
        if kind=='sleeve':
            return mix(rgb*light[...,None], (226,205,158), .62*stitch)
        # Repeated stepped lozenges between two narrow woven stripes.
        green = kind=='wrap'
        thread = np.sin(364*u+1.6*grain)*np.sin(197*v+.68*np.sin(29*u)+grain)
        cloth = rgb*(light+(.066 if green else .069)*thread)[...,None]
        t = abs(v-.929)
        tooth = abs((u*(34 if green else 24))%1-.5)
        diamond = abs(t/.031+tooth*2-1.)
        band = smooth(t,.048,.042)
        yarn = (215,186,117) if green else (139,77,43)
        cloth = mix(cloth,(46,53,35) if green else (239,217,176),band*.67)
        motif = np.maximum(.94*bump(t,.039,.005),.92*bump(diamond,0,.24))
        if green:
            # Join the stripe across the turn over the forward hip.
            motif = np.maximum(motif,.81*bump(t,.038,.009))
        else:
            motif = np.maximum(.84*bump(t,.039,.006),.82*bump(diamond,0,.32))
        return mix(cloth,yarn,motif*band)
    if kind=='hand':
        x = (u-.5)*4
        knuckle = bump(v,.24,.086)+.75*bump(v,.61,.082)
        light = 1+.21*knuckle-.28*bump(v,.34,.024)-.18*bump(v,.7,.027)
        nail = np.hypot(np.minimum(abs(x),abs(1-x))/.14,(v-.904)/.068)
        tips = mix(rgb*light[...,None],(119,62,38),.53*bump(nail,1,.19))
        tips = mix(tips,(242,181,137),smooth(nail,1,.73))
        return np.where((u>=.5)[...,None], tips, rgb*(1+.07*np.cos(16*np.pi*u+v)*bump(v,.46,.32))[...,None])
    if kind=='arm':
        return rgb*(1+.06*np.sin(6*np.pi*u+v)*bump(v,.7,.21))[...,None]
    if kind=='staff':
        fibre = .098*np.sin(54*u+1.8*np.sin(33*v))+.057*np.sin(91*u+24*v)
        wrap = smooth(v,.717,.733)*smooth(v,.843,.824)
        return mix(rgb*(1+fibre)[...,None],tone((116,69,39),.93+.26*np.sin(362*v+6*u)),wrap)
    if kind=='strap':
        edge = bump(abs(u-.5),.23,.064)
        return mix(rgb,(213,159,92),.92*edge*smooth(np.sin(97*v),-.3,.2))
    return rgb


# Source patch coordinates in the ordinary paint sheet. New rectangles have
# six texels of bleed on each side so a filtered tip stays the same colour.
PATCHES = {
    'settler': {
        'portrait': ((1224,255,140,82),(0,901,175,105)),
        'gown': ((715,675,294,144),(0,0,500,237)),
        'wrap': ((1034,675,274,124),(0,250,500,214)),
        'sleeve': ((595,675,94,104),(0,477,207,213)),
        'hand': ((85,675,144,66),(0,703,332,184)),
        'arm': ((1414,674,54,104),(224,477,111,213)),
        'staff': ((1474,674,28,244),(351,477,72,521)),
        'strap': ((695,674,14,84),(441,477,48,212)),
    },
}


def settler_surface(p, source, colours=None):
    """Work in the garment and baggage frames, so the marks cross UV seams."""
    x,y,z = p.T
    shift, light = np.zeros(len(x)), np.ones(len(x))

    def paint(where, colour, opacity):
        if colours is not None:
            colours[where] = mix(colours[where],colour,np.broadcast_to(opacity,x.shape)[where])

    # The upper veil rests flat on the head. Folds hang beside the face
    # and over the nape, well below the crown.
    veil = (source==222)
    drop = smooth(z,41.2,38.1)*smooth(z,33.6,35.7)
    back = smooth(y,-2.4,-4.7)
    fall = x+.1*(z-36)+.17*np.sin(1.2*z+.48*x)
    nape = bump(fall,-2.15,.59)-.72*bump(fall,-1.23,.47)+.86*bump(fall,.89,.76)-.54*bump(fall,1.81,.58)
    temple = y-.25*np.sin(.91*z+.75*x)
    side = bump(temple,-1.22,.7)-.61*bump(temple,-2.23,.47)
    rim = bump(y+.17*x,.39,.39)*smooth(abs(x),1.6,2.7)*smooth(z,42.4,40.5)
    cloth = drop*(nape*back+side*(1-back))+.51*rim
    crown = bump(x,2.4,1.04)*bump(y,-2.16,1.12)*bump(z,42.57,1.08)
    shift[veil] = (.123*cloth+.319*crown)[veil]
    paint(veil,(232,220,193),.92*crown)
    clean = smooth(-y,2.95,4.36)*smooth(z,34.9,37.4)
    paint(veil,(222,212,190),.68*clean)
    light[veil] += .145*cloth[veil]

    # The long mantle falls from two shoulders. Short folds in front
    # gather towards the pin. Its loose end is bound above the fringe.
    mantle = source==1142
    rear = smooth(y,1.,-2.)
    drape = x-.16*(34-z)+.43*np.sin(.34*z+.59*x)
    phase = 1.94*drape+.54*np.sin(.68*x+z*.18)
    fan = np.arctan2(z-32.6, np.hypot(x-1.9,y-3.8))
    pull = np.cos(8*fan+.23*x)
    fullness = smooth(z,36.6,33.)
    roll = (np.cos(phase)-.13*np.cos(phase*2))*rear+pull*(1-rear)
    edge = z-(10.75+.27*(x-7.5)**2)
    border = smooth(x,4.3,5.1)*smooth(z,16,13.7)
    welt = border*bump(edge,1.06,.22)
    # Protect the thin double layer over the left shoulder. It has almost
    # no clearance between the turned back cloth and its facing.
    clearance = smooth(x,-6.,-4.1)
    hem = np.interp(x,[-10,-7,-5,-4,-1.7,.3,2,4.6,8.5,10.4],
                    [27.9,27.8,28.2,28.4,29.7,31.25,32.,31.3,30.5,29.3])
    t = z-hem
    front = smooth(y,.15,1.47)
    shift[mantle] = (((.073+.124*fullness)*roll*clearance+.08*welt)
                     +.048*front*bump(t,.77,.15))[mantle]
    grain = np.sin(11.4*x+.43*np.sin(2.6*z))*np.sin(15.7*z+.84*np.sin(x))
    light[mantle] += (.165*roll+.045*grain-.28*welt+.17*border*bump(edge,1.41,.2))[mantle]
    paint(mantle,(221,147,97),.61*border*bump(edge,1.39,.109)*smooth(np.sin(10*x+z),-.42,.18))
    thread = np.cos(13.3*x+.82*np.sin(z*1.6))*np.cos(11.9*z+.7*np.sin(x*2.7))
    light[mantle] += (.067*thread*front)[mantle]
    paint(mantle,(92,36,23),front*.91*smooth(abs(t-.68),.66,.47))
    paint(mantle,(228,158,90),front*.94*bump(abs(t-.68),.41,.107))
    chain = abs(t-.68)-.21*np.cos(4.5*x)
    paint(mantle,(231,165,101),front*.96*bump(chain,0,.117))
    pin = source==2389
    radius = np.hypot(x-1.95,z-33.)
    light[pin] += (.39*bump(radius,.6,.089)-.22*bump(radius,.46,.085)+.22*bump(radius,0,.24))[pin]

    # The roll slopes up a little towards the right shoulder.
    pack = source==2837
    along = .973*(x-2.6)+.23*(y+8.1)+.056*(z-32.2)
    across = -.23*(x-2.6)+.973*(y+8.1)+.24
    up = z-32.2-.056*along
    r = np.hypot(across,up)
    theta = np.arctan2(up,across)
    roll = pack & (up>-2.11) & (r<2.77) & (abs(along)<5.35)
    end = smooth(abs(along),3.48,4.37)*smooth(r,2.12,1.75)
    spiral = 2*np.pi*r/.615-theta*np.sign(along)
    groove = bump(np.cos(spiral),1,.38)
    band = abs(abs(along+.12)-2.84)
    strap = smooth(band,.4,.32)
    relief = -.13*bump(band,0,.56)+.072*bump(band,.48,.16)+.036*np.sin(7*theta+.41*along)
    shift[roll] = (relief*(1-end)-.088*end*groove)[roll]
    paint(roll,(202,178,134),.94*end)
    paint(roll,(61,34,22),.9*end*groove)
    paint(roll,(244,219,161),.73*end*bump(np.cos(spiral-.91),1,.17))
    paint(roll,(76,43,23),.93*strap)
    paint(roll,(191,124,69),.76*strap*bump(band,.26,.061))
    light[roll] += (.063*np.sin(16*theta+along)+.14*bump(band,.54,.11)-.15*bump(band,.43,.09))[roll]

    sack = pack & ~roll
    angle = np.arctan2(x-2.65,-y-7.54)
    height = z-28.78+.21*np.sin(2*angle)+.14*np.cos(5*angle)
    gathers = 13*angle+1.4*np.sin(3*angle+.48*z)+.27*z
    crease = np.cos(gathers)*smooth(z,23.1,28.6)
    neck = bump(height,0,.57)
    cord = bump(abs(height),.145,.136)
    shift[sack] = (.152*crease-.17*neck+.091*cord)[sack]
    seam = bump(abs(angle+.13)-.75,0,.032)
    light[sack] += (.25*crease-.25*neck+.047*grain-.33*seam)[sack]
    paint(sack,(215,163,91),.74*seam*smooth(np.sin(z*12),-.31,.12))
    paint(sack,(63,35,18),.86*bump(height,0,.39))
    paint(sack,(238,192,122),cord*(.68+.21*np.cos(84*angle+10*height)))
    return shift,light


def shade_original(original, mesh, parts):
    canvas = archers.Paint(np.asarray(original,float), [mesh])
    used = canvas.used
    source = parts[mesh.f[canvas.tri[used],0]]
    colours = canvas.c[used]
    _, light = settler_surface(canvas.p[used],source,colours)
    canvas.c[used] = colours*light[:,None]
    return canvas.finish()


def colour(name, original):
    image = Image.new('RGB',(2048,1024))
    image.paste(original.filter(ImageFilter.UnsharpMask(radius=1.1,percent=54,threshold=5)))
    for kind, ((x,y,w,h),(left,top,width,height)) in PATCHES[name].items():
        src = original.crop((x,y,x+w,y+h)).resize((width,height),Image.Resampling.BICUBIC)
        v,u = np.mgrid[0:height,0:width]
        rgb = brush(np.asarray(src,float), (u+.5)/width, (v+.5)/height, kind)
        block = np.pad(rgb, ((6,6),(6,6),(0,0)),mode='edge')
        image.paste(Image.fromarray(block.round().clip(0,255).astype('u1')), (1536+left,top))
    return image


def sculpt(name,p,uv,bone,source,faces):
    gloss = np.where(np.isin(bone,[8,9,14,15]), 14., 3.)
    shift = settler_surface(p,source)[0]
    original = uv.copy()
    uv[:,0] *= .75
    for kind,(box,(left,top,width,height)) in PATCHES[name].items():
        inside,u,v = patch(original,box)
        if kind=='portrait':
            inside = (source>=764)&(source<809)
        if np.any(inside[faces].sum(1) % 3):
            raise ValueError(f'{name} has a seam across {kind}')
        shift[inside] = np.broadcast_to(relief(u,v,kind),shift.shape)[inside]
        uv[inside] = (np.stack([u[inside]*width,v[inside]*height],1)+[1542+left,top+6])/[2048,1024]
        if kind in ('strap','staff'):
            gloss[inside] = 38
    gown = (source>=4122)&(source<4423)
    shift[gown] *= smooth(p[gown,2],9.6,12)
    forearm = (source>=5037)&(source<5091)
    shift[forearm] += .088*bump(p[forearm,1],.79,1.63)
    shift[bone==0] = 0
    return shift, gloss


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('name',choices=PATCHES)
    args = parser.parse_args()
    build(args.name, F.ROOT/'assets/tabletop'/('unit-'+args.name+'-close'))
