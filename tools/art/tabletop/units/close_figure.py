"""Close views of a bare head and an arm grasping a shaft, in footman.py's standing and hand frames."""
import numpy as np
import footman as F
from footman import bump, smooth, unit, mix, tone, grid, tube, noise, ring, closed

HAIR = (62, 42, 30)
HEAD = F.HIPS + F.HEAD_AT
SCALP = {'Head': 1.}


def face(u, v):
    x, z = (u - .5) * 7.8, 4.9 - 6.3 * v
    a = abs(x)
    out = F.face(beard=None, tan=F.SKIN)(u, v)
    fuzz = noise(116, u.shape, (25, 117)) - .5
    line = .49 + .55 * smooth(a, .46, .74) + 1.53 * smooth(a, 1.35, 2.45) + .43 * fuzz
    out = mix(out, F.strands(HAIR, u, v, 6, (13, 84)),
              smooth(z, line + .4, line - .3) * smooth(z, -.95, -.5) * smooth(a, 3.3, 2.9))
    # A thin warm edge to the cheekbone, cold shadow in the temple and under the lower lip.
    cheek = bump(a, 1.03, .48) * bump(z, 2.02, .27)
    brow = bump(a, .88, .69) * bump(z, 3.27, .16)
    ridge = bump(x, -.065, .135) * bump(z, 2.1, .84)
    out = mix(out, (255, 202, 140), .68 * cheek + .57 * brow + .83 * ridge)
    shade = bump(a, 1.6, .33) * bump(z, 2.71, .58) + bump(a, .52, .12) * bump(z, 1.55, .4)
    out = mix(out, (101, 55, 45), .52 * shade)
    out = mix(out, (55, 27, 21), .9 * bump(a, .29, .15) * bump(z, 1.34, .077))
    out = mix(out, (48, 25, 16), .92 * bump(a, .83, .49) * bump(z, 2.92 + .16 * a, .123))
    out = mix(out, (235, 161, 99), .64 * bump(a, .81, .39) * bump(z, 2.26, .084))
    lid = .097 * np.sqrt(np.clip(1 - ((a - .81) / .438) ** 2, 0, 1))
    white = smooth(abs(z - 2.452), lid + .008, lid - .032)
    out = mix(out, (169, 135, 101), white)
    out = mix(out, (68, 42, 28), white * smooth(np.hypot(a - .8, z - 2.52), .225, .18))
    out = mix(out, (75, 43, 29), .85 * bump(z, 2.485 + lid, .052) * smooth(a, 1.33, 1.18) * smooth(a, .3, .46))
    out = mix(out, (214, 162, 107), .55 * bump(x + .066, np.sign(x) * .8, .038) * bump(z, 2.49, .043))
    return mix(out, (216, 129, 96), .73 * bump(a, .15, .29) * bump(z, .7, .07))


def locks(u, v):
    strand = .066 * np.sin(23 * u + 2.4 * v) + .038 * np.cos(42 * u - 4 * v)
    base = tone(HAIR, .81 + .41 * bump(u, .55, .24) + strand)
    return mix(base, (107, 62, 33), .61 * bump(v, .74, .19) * bump(u, .5, .31))


def head(sheet, fine):
    # Closely spaced cuts across the bridge, the sockets, two lips and the chin.
    x = np.r_[np.linspace(0, 1.6, 19), np.linspace(1.76, 3.9, 10)]
    z = np.r_[4.9, 4.55, 4.15, 3.7, np.linspace(3.5, -.43, 46), -.62, -.9, -1.4]
    if not fine:
        x, z = x[::2], z[::2]
    side = np.r_[-x[:0:-1], x]
    s, h = np.meshgrid(side, z)
    a = abs(s)
    lid = .097 * np.sqrt(np.clip(1 - ((a - .81) / .438) ** 2, 0, 1))
    relief = (.39 * bump(a, .82, .35) * bump(h, 2.51, .28)
              + .12 * bump(abs(h - 2.452), lid + .05, .079) * bump(a, .8, .36)
              + .145 * bump(a, .83, .57) * bump(h, 3.04, .18)
              + .136 * bump(a, 1.14, .44) * bump(h, 1.94, .33)
              - .142 * bump(a, .29, .094) * bump(h, 1.35, .074)
              + .085 * bump(s, 0, .48) * bump(h, .69, .078))
    p = HEAD + F.skull(s, h, .85, grow=relief)
    weights = F.trunk(np.where(h < -.2, h + F.HEAD_AT[2], 16))
    out = [grid(p, sheet.patch('portrait', 366, 320, face), weights, us=.5 + side / 7.8,
                vs=(4.9-z)/6.3, inside=HEAD + np.stack([0*z, 0*z, z], 1), gloss=21)]
    hair = sheet.patch('locks', 104, 170, locks)
    # A close cap with irregular locks swept away from the crown. Each lock tapers at both ends.
    def scalp(a, t):
        far = abs(np.arctan2(np.sin(a), np.cos(a))) / np.pi
        edge = 4.5 - .25 * bump(far, 0, .1) - 1.75 * smooth(far, .2, .36) - 1.1 * smooth(far, .36, .42)
        edge += .93 * bump(far, .45, .05) - 1.3 * smooth(far, .5, .75) + .13 * np.sin(9 * a)
        h = 5.64 + (edge - 5.64) * t ** 1.3
        return HEAD + F.skull(a * 2.05, h, grow=.375 - .155 * smooth(t, .84, 1))

    a = np.linspace(-np.pi, np.pi, 45 if fine else 25)
    cap = [scalp(a, t) for t in np.linspace(0, 1, 12 if fine else 8)]
    # Turn the roots under at the nape so the light cannot show through the scalp.
    cap.append(cap[-1] + (HEAD + [0,0,2.4] - cap[-1]) * .23)
    out.append(grid(closed(cap, (True, False)), sheet.patch('roots', 240, 130,
                    lambda u, v: tone((53,35,24), .94 + .12*noise(61,u.shape,(8,39)))), SCALP, inside=HEAD + [0, 0, 3]))
    first_lock = len(out)
    rng = np.random.default_rng(42)
    # Short curls start among the roots of their neighbours. A separate sweep crosses the crown.
    t = np.linspace(0, 1, 8 if fine else 5)
    for i in range(52):
        angle = i * 2.39996
        end = rng.uniform(.87, 1.058) if i < 29 else rng.uniform(.45, .845)
        start = end * rng.uniform(.24, .61)
        bend = rng.choice([-1, 1]) * rng.uniform(.15, .41)
        wave = angle + bend * np.sin(t * rng.uniform(3.2, 5.3)) + rng.uniform(-.26, .26) * t
        path = scalp(wave, start + t * (end - start))
        if i >= 45:
            u = (i - 48) * .36
            path = HEAD + np.stack([1.54 * (2*t-1), u + .37*np.sin(6*t + i*2.7),
                                    5.60 - .17*u*u - .45*(2*t-1)**2 + .082*np.sin(7*t+i)], 1)
        profile = .13 + .87 * np.sin(t * np.pi) ** .68
        width = rng.uniform(.24, .46)
        normal = unit(path - HEAD - [0, 0, 3])
        path += normal * (.11 * np.sin(6*t + i))[:, None]
        out.append(tube(path, np.stack([width * profile, .22 * profile], 1),
                        8 if fine else 4, hair, SCALP, gloss=0, look=normal[len(t)//2]))
    # Sideburns down to the chin and the divided moustache above the mouth.
    for sign in (-1, 1):
        tips = rng.uniform(-.13, .23, 13)
        for i in range(0, 13, 1 if fine else 2):
            side = .09 + .171 * i
            top = tips[i] + .43 + .51 * smooth(side, .45, 1.2) + 1.55 * smooth(side, 1.42, 2.14)
            t = np.linspace(0, 1, 6 if fine else 4)
            h = top - t * (top + .52 - .89 * (side / 2.25) ** 2)
            path = HEAD + F.skull(sign * side * (1 - .16 * t), h, .85, grow=.05)
            out.append(tube(path, .025 + .126 * np.sin(np.pi * t), 6 if fine else 4, hair, SCALP))
        for i in range(3 if fine else 1):
            t = np.linspace(0, 1, 7)
            path = HEAD + F.skull(sign * (.035 + .68 * t), 1.19 - .072 * i - .31 * t ** 2, .85, grow=.066)
            out.append(tube(path, .025 + .069 * np.sin(np.pi * t), 7, hair, SCALP))
        ear = sheet.patch('ear', 84, 54, lambda u, v: tone((190, 110, 75), .72 + .65 * bump(v, .4, .195)))
        rings = [ring(HEAD + [sign * (1.84 + d), -.27, 2.34], np.array([0, 1, 0]), np.array([0, 0, 1]),
                      .43 * r, .68 * r, 17 if fine else 8) for d, r in [(0, .8), (.23, 1), (.41, .9), (.44, .7), (.27, .52), (.23, .2)]]
        out.append(grid(closed(rings, (False, True)), ear, SCALP, inside=HEAD + [0, 0, 2.34]))
    # At play distance each curl spans only a pixel or two. Shade it with the
    # broader head plane, keeping the ridges on the closest copy.
    for mesh in out[first_lock:]:
        normals = mesh.v['n'][:, :3]
        broad = unit(mesh.v['p'] - HEAD - [0, .1, 2.7])
        weight = .84 if fine else .29
        normals[:] = np.rint(127*unit(weight*normals/127 + (1-weight)*broad))
        # Thin tips use coarse mips. Leave room for filtering inside the brown patch.
        uv = mesh.v['uv']
        centre = (np.array(hair[:2]) + .5*np.array(hair[2:])) / F.SHEET * 65535
        if np.all(abs(uv - centre) <= .51*np.array(hair[2:])/F.SHEET*65535):
            uv[:] = np.rint(centre + .62*(uv-centre))
    return out


def sinew(u, t):
    a = 2 * np.pi * u
    # The upper arm bulges inside the bend. The extensor group sweeps towards the thumb.
    c = np.cos(a)
    upper = (.18 * bump(c, .96, .37) + .085 * bump(c, -.93, .38)) * bump(t, .69, .17)
    outer = np.cos(a - 1.9 + (t - 1.1) * 1.7)
    fore = (.16 * bump(outer, 1, .25) - .08 * bump(outer, .5, .19)) * bump(t, 1.37, .33)
    tendons = .053 * bump(np.sin(a * 2 + t), 1, .13) * bump(t, 1.81, .19)
    return 1.32 * upper + 1.44 * fore + 1.9 * tendons - .158 * bump(t, 1, .06) * smooth(c, .33, .9)


def skin(u, v):
    relief = sinew(u, 2.08 * v)
    wash = noise(132, u.shape, (15, 10)) - .5
    light = .98 + .46 * relief + .088 * wash - .34 * bump(v, .3, .06)
    light -= .042 * bump(v, .94 + .007 * np.sin(13 * u), .023)
    return mix(F.arm_paint(u, v), F.SKIN, .42) * light[..., None]


def arm(man, sheet, fine, side):
    # Keep the existing shoulder, elbow and wrist rings and their joint weights.
    box = sheet.patch('working-arm', 232, 320, skin)
    source = F.arm(man, side, 0, box, start=.42, lean=.93)
    rings = source.v.reshape(-1, 11)
    t = (rings['uv'][:, 0, 1] / 65535 * F.SHEET[1] - box[1] - 3) / (box[3] - 6)
    v = np.linspace(t[0], t[-1], 34 if fine else 16)
    u = np.linspace(0, 1, 25 if fine else 13)

    def interpolate(values):
        return np.stack([np.interp(v, t, col) for col in values.T], 1)

    p = interpolate(rings['p'].reshape(len(t), -1)).reshape(len(v), 11, 3)
    mid = p[:, :-1].mean(1)
    radial = p - mid[:, None]
    # Periodic cubic interpolation keeps the arm round between the original ten columns.
    def around(q):
        i = (u * 10).astype(int)
        f = (u * 10 - i)[None, :, None]
        a, b, c, d = (q[:, (i + offset) % 10] for offset in (-1, 0, 1, 2))
        return b + .5 * f * (c - a + f * (2*a - 5*b + 4*c - d + f * (3*(b-c) + d-a)))

    radial = around(radial)
    shape = sinew(u, v[:, None] * 2.08) + .064*smooth(v[:, None], .88, .98)
    points = mid[:, None] + radial + unit(radial)*shape[..., None]
    weights = interpolate(source.w.reshape(len(t), 11, -1)[:, 0])
    return grid(points, box, np.repeat(weights, len(u), 0), vs=v, inside=mid, gloss=10)


def fingers(u, v):
    # The backs of the joints catch light, the two sides turn into the finger gaps.
    joint = bump(v, .25, .079) + bump(v, .57, .074)
    crease = bump(v, .32, .03) + bump(v, .65, .025)
    flank = bump(abs(u - .5), .25, .088)
    light = .94 + .24 * joint - .26 * crease - .47 * flank
    out = tone(F.SKIN, light)
    nail = np.hypot((u-.5)/.126, (v-.86)/.098)
    out = mix(out, (129, 72, 49), .65*bump(nail, 1, .19))
    return mix(out, (240, 176, 128), smooth(nail, 1, .74))


def fist(man, sheet, fine, side):
    """Palm in the original pose, four separate curled fingers and the opposing thumb."""
    box = sheet.patch('hand', 162, 95, lambda u,v: tone(F.SKIN, .99 + .09*v))
    out = F.fist(man, side, 0, box)[:1]
    hold = man.rest[F.B[f'hand_{side}']]
    bone = {f'hand_{side}': 1.}
    mirror = 1 if side == 'r' else -1
    finger = sheet.patch('finger', 96, 156, fingers)
    for z, thick, end in [(.96, .302, 162), (.32, .31, 170), (-.32, .297, 164), (-.92, .269, 154)]:
        t = np.linspace(0, 1, 17 if fine else 8)
        # Start on the back of the hand. Curl round the shaft towards the thumb.
        a = np.radians(-38 + (end + 38) * t)
        joint = bump(t, .25, .097) + .82*bump(t, .57, .087)
        radius = .747 + .109*joint + .071*bump(t, .05, .13)
        points = np.stack([-mirror * radius * np.cos(a), F.PALM + radius * np.sin(a),
                           z - .12*t + .025*z*np.sin(t*np.pi)], 1)
        pad = 1 + .132*joint - .41*smooth(t, .88, 1)
        rings = [ring(q, np.array([-mirror * np.cos(angle), np.sin(angle), 0]), np.array([0, 0, -1]),
                      .345 * k, thick * k, 12 if fine else 6, 2.55, -90) for q, angle, k in zip(points, a, pad)]
        out.append(grid(closed(rings, (False, True)), finger, bone, vs=np.r_[t, 1.],
                        inside=np.vstack([points, points[-1]]), gloss=17).move(hold))
    # Lay the thumb across the index finger. Its nail faces up, towards the spear point.
    thumb = np.array([[-.05,.65,.76], [.34,.87,.94], [.59,1.24,1.03], [.74,1.77,1.09],
                      [.73,2.16,1.08], [.64,2.44,1.06], [.47,2.67,1.04], [.25,2.84,1.01],
                      [.04,2.93,.96], [-.11,2.95,.89]]) * [mirror, 1, 1]
    out.append(tube(thumb, [.42,.46,.42,.4,.39,.39,.34,.32,.28,.16], 14 if fine else 8,
                    finger, bone, gloss=16, look=[0,0,-1]).move(hold))
    return out
