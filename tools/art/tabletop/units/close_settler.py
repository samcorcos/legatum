"""Carving, cloth, leather and paint for the close Settler."""
import numpy as np
from PIL import Image, ImageFilter

import archers
from close_paint import brush, patch, relief
import footman as F
from footman import smooth, bump, unit, mix, tone


TOPOLOGY = 'a955e06ef9aa74726ab7335b890c745b46709ccea32d9a82faaa446328590dd9'
TARGETS = 14700, 39300


def priorities(priority, data, bones):
    priority[data[:,13]==222] = 1.1
    priority[data[:,13]==1142] = 1.24
    priority[data[:,13]==2837] = 2.27


def round_edges(bend, mid):
    # Leave the hem and the return of the dark lining together.
    bend *= smooth(mid[:,2],9.6,11.4)
    fold = mid[:,13]==1142
    bend[fold] *= smooth(mid[fold,0],-6.,-4.1)


def mark(mesh, data):
    # Several disconnected paint islands belong to each sewn garment.
    for anchor in (222,1142,2389,2837):
        same = mesh.part==mesh.part[anchor]
        same[764:809] = False
        data[same,13] = anchor


def swatches(image):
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


def equipment(mesh, fine):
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


# Source patch coordinates in the ordinary paint sheet. New rectangles have
# six texels of bleed on each side so a filtered tip stays the same colour.
PATCHES = {
    'portrait': ((1224,255,140,82),(0,901,175,105)),
    'gown': ((715,675,294,144),(0,0,500,237)),
    'wrap': ((1034,675,274,124),(0,250,500,214)),
    'sleeve': ((595,675,94,104),(0,477,207,213)),
    'hand': ((85,675,144,66),(0,703,332,184)),
    'arm': ((1414,674,54,104),(224,477,111,213)),
    'staff': ((1474,674,28,244),(351,477,72,521)),
    'strap': ((695,674,14,84),(441,477,48,212)),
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
    # The cloth and lining almost touch at the shoulder and behind the
    # left arm. Keep the painted folds there without raising the mesh.
    clearance = smooth(x,-6.,-4.1)*(1-smooth(x,4.8,6.2)*smooth(z,32.5,30.5)*smooth(y,0.,-1.5))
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


def colour(original, mesh, parts):
    original = shade_original(original, mesh, parts)
    image = Image.new('RGB',(2048,1024))
    image.paste(original.filter(ImageFilter.UnsharpMask(radius=1.1,percent=54,threshold=5)))
    for kind, ((x,y,w,h),(left,top,width,height)) in PATCHES.items():
        src = original.crop((x,y,x+w,y+h)).resize((width,height),Image.Resampling.BICUBIC)
        v,u = np.mgrid[0:height,0:width]
        rgb = brush(np.asarray(src,float), (u+.5)/width, (v+.5)/height, kind)
        block = np.pad(rgb, ((6,6),(6,6),(0,0)),mode='edge')
        image.paste(Image.fromarray(block.round().clip(0,255).astype('u1')), (1536+left,top))
    return image


def sculpt(p,uv,bone,source,faces):
    gloss = np.where(np.isin(bone,[8,9,14,15]), 14., 3.)
    shift = settler_surface(p,source)[0]
    original = uv.copy()
    uv[:,0] *= .75
    for kind,(box,(left,top,width,height)) in PATCHES.items():
        inside,u,v = patch(original,box)
        if kind=='portrait':
            inside = (source>=764)&(source<809)
        if np.any(inside[faces].sum(1) % 3):
            raise ValueError(f'Settler has a seam across {kind}')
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
