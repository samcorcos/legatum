"""Relief and painted highlights for parts enlarged on a close figure’s sheet."""
import numpy as np

import footman as F
from footman import smooth, bump, mix, tone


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
