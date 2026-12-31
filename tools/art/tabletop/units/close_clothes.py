"""Linen and leather on the ordinary levy, in the standing and weapon frames."""
import numpy as np
import footman as F
import spears as S
from footman import bump, smooth, noise, mix, tone, grid, tube, unit


def skirt_phase(u, v):
    # Keep the thirteen broad folds of the ordinary levy aligned through the zoom.
    a = 2*np.pi*u
    return 13*a + .6*np.sin(3*a) + .36*(1-v)*np.sin(4*a)


def pleats(u, v, skirt):
    a = 2*np.pi*u
    if skirt:
        phase = skirt_phase(u, v)
        return smooth(v, .035, .26)*(.18 + .158*v)*(np.cos(phase) - .22*np.cos(2*phase))
    phase = 11*a + .87*np.sin(3*a + v) + .35*np.sin(5*a - 2*v)
    # Slack folds radiate from the neck and bunch over the belt.
    span = abs(u-.5)*2
    sag = v + .85*span**2 + .038*np.sin(a*4)
    chest = (.16*bump(sag, .35, .074) - .12*bump(sag, .43, .04)
             + .11*bump(sag, .51, .053)) * smooth(span, .53, .24)
    fall = phase + 1.46*v
    flutes = (.19 + .103*smooth(v, .48, .82))*(np.cos(fall) - .28*np.cos(2*fall))
    overhang = .19*bump(v, .876, .062) - .15*bump(v, .977, .035)
    return chest + flutes*smooth(v, .03, .25)*smooth(v, .98, .71) + overhang


def weave(kind):
    def paint(u, v):
        # Broad value changes follow the cloth. Threads fall below the fold contrast.
        threads = noise(36, u.shape, (8, 91)) + noise(37, u.shape, (57, 8)) - 1
        light = 1 + .067*threads
        if kind == 'skirt':
            phase = skirt_phase(u, v)
            light += (.135*np.cos(phase-.48) - .094*bump(np.cos(phase), -1, .34))*(.54+.46*v)
        elif kind == 'sleeve':
            phase = 10*np.pi*u
            light += (.124*np.cos(phase-.55) - .106*bump(np.cos(phase), -1, .25))*smooth(v, .18, .8)
        if kind == 'tunic':
            d = np.minimum(abs(v-.03)-.021, (abs(abs(u-.5)*28-3.1)-.185)/11)
        else:
            d = abs(v-.955)-(.025 if kind == "skirt" else .031)
        light -= .24*bump(d, .008, .008)
        light += .25*bump(d, -.018, .006)
        linen = mix(tone((218, 203, 172), light), tone(S.MADDER, light), smooth(d, .001, -.001))
        stitch = (kind != "tunic")*smooth(np.cos(2*np.pi*71*u), -.3, .25)*bump(v, .982, .009)
        return mix(linen, (246, 202, 143), .88*stitch)
    return paint


def drape(rows, box, fine, skirt):
    n = (78 if fine else 52) if skirt else (80 if fine else 40)
    v = np.linspace(0, 1, (15 if fine else 8) if skirt else (25 if fine else 12))
    h, *widths = np.array(rows).T
    z = h[0] + v*(h[-1]-h[0])
    rings = np.stack([z, *(np.interp(-z, -h, w) for w in widths)], 1)
    p = F.around(rings, n)
    mid = p[:, :-1].mean(1)
    way = unit(p-mid[:, None])
    ripple = pleats(np.linspace(0, 1, n+1), v[:, None], skirt)
    p += way*ripple[..., None]
    if not skirt:
        p[..., 2] -= .23*bump(v[:, None], .88, .06)
    return grid(p, box, (F.hanging if skirt else S.on_trunk)(p), inside=mid, gloss=5)


def sandals(sheet, fine):
    leather = sheet.patch('straps', 120, 60, S.leather(83, (102, 54, 29)))
    skin = sheet.patch('toes', 80, 84, lambda u,v: mix(tone(F.SKIN, .79+.28*bump(u, .5, .2)),
                                                     (227, 155, 106), bump(v, .8, .15)*bump(u, .5, .15)))
    for side, sign in [('l', 1), ('r', -1)]:
        bone = {f'foot_{side}': 1.}
        base = np.array([sign*F.HIP, 0, F.FLOOR])
        for i in range(5):
            x = sign*(i*.452-.968)
            path = base + [[x, 3.28, .5], [x, 3.88-.05*i, .53], [x, 4.37-.11*i, .45]]
            size = .294-.021*i
            yield tube(path, [size, size, size*.74], 8 if fine else 5, skin, bone, look=[0,0,-1])
        for y, w, h in [(.65, 1., 1.8), (2.65, 1.36, 1.08)]:
            a = np.linspace(-1.62, 1.62, 13 if fine else 8)
            path = base + np.stack([w*np.sin(a), y+.11*np.sin(a), .28+(h-.28)*np.cos(a)], 1)
            yield tube(path, [(.087,.24)]*len(a), 6 if fine else 4, leather, bone,
                       look=[0,1,0], power=4, start=45, gloss=48)
        yield tube(base + [[0,.5,1.81],[0,1.52,1.42],[0,2.77,1.12]],
                   [(.18,.082)]*3, 6, leather, bone, power=4, gloss=48)


def ash(u, v):
    grain = np.sin(u*61 + 2*np.sin(v*17+u*5))
    return tone(S.WOOD, .98 + .135*grain + .31*(noise(81, u.shape, (9, 36))-.5))


def spear(sheet, fine):
    bone = {F.WEAPON: 1.}
    wood = sheet.patch('ash', 90, 400, ash)
    yield tube([[0,0,h] for h in (-25.2,-25.,0,12.7)], [.3,.46,.5,.44], 16 if fine else 9, wood, bone, gloss=32)
    cord = sheet.patch('straps')
    a = np.linspace(0, 9*np.pi, 54 if fine else 31)
    path = np.stack([.462*np.cos(a), .462*np.sin(a), 11.83+.031*a], 1)
    yield tube(path, .103, 5 if fine else 4, cord, bone, look=[0,0,1])
    metal = sheet.patch('socket', 110, 178, lambda u,v: tone((187,137,69), .91+.39*noise(17,u.shape,(19,23))))
    yield tube([[0,0,h] for h in (12.68,12.8,12.91,14.95)], [.55,.58,.52,.408],
               16 if fine else 10, metal, bone, gloss=163)
    def worn(u,v):
        wear = noise(76,u.shape,(17,5))
        edge = smooth(abs(u-.5), .405, .49)
        facet = .82 + .28*smooth(u,.46,.54) + .14*bump(u,.5,.033)
        return tone((193, 148, 83), facet + .045*wear + edge*(.17+.083*wear))
    blade = sheet.patch('blade', 96, 156, worn)
    x = np.array([-1,-.82,-.19,0,.19,.82,1])
    for sign in (-1,1):
        p = [np.stack([w*x, sign*d*np.array([0,.21,.56,1,.56,.21,0]),np.full_like(x,h)],1)
             for h,w,d in [(14.8,.4,.4),(15.46,.86,.29),(16.1,1.12,.25),(18.2,.8,.18),(20.6,.03,.02)]]
        yield grid(p, blade, bone, us=.5+.5*x, inside=[0,-sign,17], gloss=151)


def collar(sheet, fine):
    # The outer edge rolls back into the linen below the shoulder seam.
    band = sheet.patch('collar', 256, 32, lambda u,v: tone(S.MADDER, .92 + .28*bump(v,.7,.14)
                                                           + .105*np.cos(2*np.pi*87*u)))
    p = F.around([(13.43,1.9,1.4,1.77), (13.58,2.06,1.54,1.98),
                  (13.31,2.94,1.99,2.36), (13.22,2.99,1.97,2.33),
                  (13.14,2.9,1.9,2.3)], 52 if fine else 30)
    return grid(p, band, S.on_trunk(p), inside=F.HIPS+[0,0,12.9], gloss=7)
