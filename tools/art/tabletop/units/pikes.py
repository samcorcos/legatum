"""Build the Pikeman, Reisläufer, Tagmatic Soldier and Crossbowman.

    python3 tools/art/tabletop/units/pikes.py [UNIT ...]
    python3 tools/art/tabletop/roll.py UNIT ... && python3 tools/art/tabletop/idle.py UNIT ...
    python3 tools/art/tabletop/rests/throwers.py tagmatic-soldier          he stands at ease
    python3 tools/art/tabletop/rests/guns.py pikeman  # after roll.py, idle.py and steps.py for these packs

Run it from anywhere with NumPy and Pillow. Face, stone, joints and walk come from the packs at SOURCE in the repository's history, so a
second run gives the same bytes. The rest is made here with `pike_figure.py`. What each man wears and how he fights is from:

- Pikeman, about 1300: iron skull cap over a mail hood, mail shirt, loose wool surcoat open in front, hose and low shoes, as foot soldiers
  wear them in the Morgan Picture Bible (Morgan Library MS M.638, about 1250). He matches the painting `units/pikeman-source.png`.
- Reisläufer, about 1515: slashed doublet, parted hose with a codpiece, plumed beret (Urs Graf, Standard Bearer of Unterwalden, 1521,
  Minneapolis Institute of Art 9346). His shirt ends in a low gathered band: the ruff came two generations later.
- Tagmatic Soldier, about 1000: lamellar coat over a tunic, mail hood, long shield (T. Dawson, "Kremasmata, Kabadion, Klibanion",
  Byzantine and Modern Greek Studies 22, 1998).
- Crossbowman, about 1300: foot in the stirrup, the string on a hook at his belt, and he stands up to draw it (Metropolitan Museum of Art
  33739, and D. Breiding, A Deadly Art, 2013).
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pike_figure import (B, STONE, WEAPON, X, Y, Z, Figure, Limb, about, after, at, between, cloth, leather, line, lit, mix, noise, onto, pchip,  # noqa: E402
                         perp, rgb, skin, steel, step, table, turned, unit, wood)  # fmt: skip

SOURCE = "de195836e"
STRIKE, FALL = 61, 40


def stripes(many, first, second, wide=0.5, seed=1):
    """Cloth in upright strips of two colours, each a little puffed."""
    def paint(u, v):
        x = u * many % 1
        edge = np.minimum(np.abs(x - wide), np.minimum(x, 1 - x))
        out = mix(rgb(first), rgb(second), step(x, wide - 0.03, wide + 0.03) * (1 - step(x, 0.97, 1)))
        light = 0.84 + 0.24 * step(edge, 0, 0.2) + 0.1 * noise(seed, u, v, 14, 4) - 0.35 * line(edge, 0, 0.01, 0.05)
        return lit(out, light)
    return paint


def band(fig, patch, rows, many, paint, **more):
    return fig.shell(patch, rows, many, paint, **more)


def shaft(fig, level, q, d, back, front, r, paint, head, tone="a9aeb6"):
    """A pike or spear along d through q: its shaft, and a head of (length, half width) with a socket."""
    d = unit(d)
    n = (8, 5, 4)[level]
    fat = (1, 1.12, 1.3)[level]
    ts = np.linspace(-back, front, (9, 5, 3)[level])
    fig.rod("shaft", [q + d * t for t in ts], np.linspace(1.08, 0.86, len(ts)) * r * fat, n, WEAPON, paint, size=(2.6, 18))
    fig.rod("butt", [q - d * (back + e) for e in (0.02, -0.02)], [0.02, r * fat], n, WEAPON, wood("6b4628"), size=(1, 1))
    long, wide = head
    rows = [(0, r * 1.05, r * 1.05), (0.24, r * 0.8, r * 0.8), (0.34, wide * 0.55, r * 0.55), (0.5, wide, r * 0.55), (0.7, wide * 0.72, r * 0.45), (1, 0.02, 0.02)]
    rows = rows if level < 2 else [rows[0], rows[3], rows[5]]
    fig.rod("point", [q + d * (front - 0.6 + long * t) for t, *_ in rows], [w for _, *w in rows], 6 if level == 0 else 4, WEAPON, blade(tone), gloss=150, up=X, size=(3.2, 7))


def blade(tone):
    def paint(u, v):
        out = lit(rgb(tone), 1.02 + 0.1 * noise(5, u, v, 6, 9) + 0.25 * line(np.abs(u - 0.5) % 0.5, 0.25, 0.02, 0.05) * (v > 0.3))
        return mix(out, lit(rgb(tone), 0.6), 0.6 * line(v, 0.28, 0.01, 0.03))
    return paint


def hat_frame(fig, middle, ahead, tip=0.0):
    """A place on the old head, and which way he faces there. `tip` lifts its front by so many degrees."""
    m, a = fig.lean["Head"], unit([*ahead, 0])
    side = np.array([a[1], -a[0], 0])
    turn = turned(np.radians(tip) * np.array([a[1], -a[0], 0]))
    return at(m, np.asarray(middle, float)), m[:, :3] @ side, m[:, :3] @ turn @ a, m[:, :3] @ turn @ Z


def kettle(fig, level, frame, wide=2.6, high=3.1, brim=1.0, tone="a0a6af"):
    """A kettle hat: a keeled crown, and a brim that turns down and comes to a soft point before and behind."""
    rows = [(wide - 0.25, -0.35), (wide + brim * 0.92, -0.72), (wide + brim, -0.6), (wide + 0.12, 0.05), (wide, 0.3), (wide * 0.95, high * 0.33), (wide * 0.8, high * 0.64), (wide * 0.5, high * 0.88), (0, high)]
    rows = rows if level == 0 else [rows[k] for k in ((0, 2, 4, 6, 7, 8) if level == 1 else (1, 4, 6, 8))]

    def shape(t, a, x, y, h):
        out = step(np.hypot(x, y), wide, wide + brim)
        crown = h > 0.4
        return x * (1 - 0.05 * out), y * (1 + 0.16 * out * np.abs(np.cos(a)) ** 5 + 0.05), h + 0.12 * crown * line(np.sin(a), 0, 0.02, 0.3)

    def paint(u, v):
        out = steel(tone, 11, wear=0.12)(u, v)
        for a in (0.0, 0.5, 1.0):
            out = mix(out, lit(rgb(tone), 1.5), 0.6 * line(u, a, 0.005, 0.012) * (v > 0.42))
            out = mix(out, lit(rgb(tone), 0.6), 0.5 * line(np.abs(u - a), 0.028, 0.002, 0.012) * (v > 0.42))
        out = mix(out, lit(rgb(tone), 1.5), 0.8 * line(v, 0.235, 0.012, 0.02))
        out = mix(out, lit(rgb(tone), 0.5), 0.6 * line(v, 0.375, 0.008, 0.035))
        rivet = np.hypot((u * 14 % 1 - 0.5) * 1.15, (v - 0.43) * 14)
        out = mix(out, rgb("c9a35c"), 1 - step(rivet, 0.10, 0.17))
        return lit(out, 0.45 + 0.55 * step(v, 0.1, 0.2))
    far = np.r_[0, np.cumsum(np.hypot(*np.diff(np.array([(wide - 0.25, -0.35), (wide + brim * 0.92, -0.72), (wide + brim, -0.6), (wide + 0.12, 0.05), (wide, 0.3), (wide * 0.95, high * 0.33), (wide * 0.8, high * 0.64), (wide * 0.5, high * 0.88), (0, high)]), axis=0).T))]
    far = far / far[-1]
    vs = far if level == 0 else far[[0, 2, 4, 6, 7, 8] if level == 1 else [1, 4, 6, 8]]
    part = fig.lathe("hat", frame, rows, (24, 14, 8)[level], B["Head"], paint, 135, shape, (18, 8), vs)
    outward(part, frame[0])


def outward(part, middle):
    """A brim's underside faces down, whatever its middle says: judge by the crown."""
    top = part.p @ Z > np.quantile(part.p @ Z, 0.8)
    if ((part.n * (part.p - middle))[top].sum()) < 0:
        part.n, part.tris = -part.n, part.tris[:, ::-1]


def ground(low, high, held):
    return held == 0


def base(fig, level):
    fig.keep(level, ground)


def upright(q, d, d0, q0):
    """What is held, moved from q0 along d0 to q along d."""
    return about(onto(unit(d0), unit(d)), q0, np.asarray(q, float))


CAPE = [(37.2, 2.45, 2.5, 47), (35.8, 2.6, 2.65, 46), (34.4, 2.6, 2.65, 42), (33.5, 2.55, 2.75, 30), (33.0, 2.6, 2.95, 9), (32.4, 2.85, 2.95, 2), (31.6, 3.6, 3.1, 0.5), (30.8, 4.7, 3.55, 0), (29.9, 5.35, 3.95, 0), (29.2, 5.5, 4.1, 0)]  # fmt: skip
COIF = [(37.4, 2.1, 2.2, 46), (35.8, 2.25, 2.3, 47), (34.4, 2.3, 2.35, 44), (33.5, 2.4, 2.6, 31), (33.0, 2.55, 2.95, 9), (32.4, 2.75, 2.85, 2), (31.8, 3.0, 2.8, 0.5), (31.2, 3.35, 2.85, 0), (30.2, 3.7, 3.0, 0), (29.0, 3.8, 3.1, 0)]  # fmt: skip


# --- Pikeman ------------------------------------------------------------------------------


def mail_of(rows, many, folds=3):
    """Dark mail at the size of its rings, so many rows and rings in a row, hanging in soft folds."""
    def paint(u, v):
        fold = np.sin(2 * np.pi * (folds * u + 0.8 * v) + 2 * noise(92, u, v, 4, 3))
        return lit(mail(u * many / 74, v * rows / 30), 0.70 * (1 + 0.20 * fold + 0.10 * noise(93, u, v, 7, 5)))
    return paint


MAIL, SLEEVE = mail_of(24, 34), mail_of(58, 34)


def wool(colour, seed, skirt=False):
    """Faded wool in loose folds, paler where it wears. A skirt's folds open downwards, and its hem is dusty."""
    def paint(u, v):
        n = noise(seed, u, v, 6, 3)
        deep = 0.14 + 0.20 * v if skirt else 0.20
        fold = np.sin(2 * np.pi * (8 if skirt else 6) * u + 1.6 * noise(seed + 1, u, v, 5, 2) + 1.5)
        out = lit(rgb(colour), 1 + deep * fold + 0.09 * n + 0.05 * noise(seed + 2, u, v, 24, 13) + 0.03 * noise(seed + 3, u, v, 90, 90))
        if skirt:
            dust = step(v + 0.10 * noise(seed + 4, u, v, 11, 4), 0.72, 1.05)
            out = mix(out, rgb("8f8468"), 0.5 * dust)
            out = lit(out, 1 - 0.3 * line(v, 0.965, 0.004, 0.01))
            return lit(out, 1 - 0.3 * line(np.minimum(u, 1 - u), 0.018, 0.003, 0.006))
        return lit(out, 1 - 0.4 * line(v, 0.045, 0.006, 0.014))
    return paint


def glove(u, v):
    """A finger of a leather glove, creased at its joints and sewn along its sides."""
    out = leather("6b432a", 66)(u, v)
    for q in (0.02, 0.36, 0.68):
        out = lit(out, 1 - 0.4 * line(v, q, 0.01, 0.05) + 0.2 * line(v, q + 0.11, 0.02, 0.06))
    return lit(out, 1 - 0.45 * (line(u, 0.0, 0.05, 0.05) + line(u, 1.0, 0.05, 0.05)))


def unwrap(p):
    """Where a place on the old head lies on the face's paint: round it from ear to ear, and down it."""
    turn = np.degrees(np.arctan2(p[:, 0] - 1.23, p[:, 1] + 0.6)) + 10
    turn = (turn + 180) % 360 - 180
    return np.clip(np.stack([(turn + 90) / 180, (37.3 - p[:, 2]) / 6.5], 1), 0, 1)


def face(u, v):
    """A weathered face with a short brown beard. `x` is degrees from the nose, `z` the height on the head."""
    x, z = u * 180 - 90, 37.3 - v * 6.5
    a = np.abs(x)
    blot = lambda at_x, at_z, wide, high: np.exp(-(((a - at_x) / wide) ** 2) - ((z - at_z) / high) ** 2)
    hair, dark = rgb("3b281c"), rgb("6e3f2a")
    out = lit(rgb("cd9471"), 1 + 0.05 * noise(201, u, v, 14, 14) + 0.10 * blot(0, 34.9, 5, 0.55) + 0.10 * blot(27, 34.85, 12, 0.3) + 0.07 * blot(0, 36.0, 26, 0.3))
    out = mix(out, rgb("b8674c"), 0.35 * blot(27, 34.65, 13, 0.35) + 0.3 * blot(0, 34.55, 6, 0.2))
    out = mix(out, dark, 0.5 * blot(20, 35.5, 11, 0.22) + 0.45 * blot(8.5, 35.0, 3, 0.5) + 0.55 * blot(7, 34.45, 3.5, 0.10) + 0.35 * blot(58, 34.8, 16, 0.9) + 0.3 * blot(17, 34.5, 3, 0.3))
    # Eyes: the white, the iris, the upper lid and the brow over them.
    lid = 35.44 - 0.0011 * (a - 20) ** 2
    out = mix(out, rgb("d9cbb9"), (1 - step(((a - 20) / 7.5) ** 2 + ((z - 35.38) / 0.10) ** 2, 0.6, 1.2)) * 0.9)
    out = mix(out, rgb("33231a"), 1 - step(((a - 20) / 3.2) ** 2 + ((z - 35.39) / 0.115) ** 2, 0.6, 1.2))
    out = mix(out, rgb("3a2319"), 0.9 * line(z, lid + 0.06, 0.02, 0.05) * (1 - step(np.abs(a - 20), 7, 10)))
    out = mix(out, dark, 0.45 * line(z, 35.24, 0.01, 0.06) * (1 - step(np.abs(a - 20), 5, 9)))
    brow = 35.66 + 0.10 * step(a, 7, 24) - 0.10 * step(a, 26, 36)
    out = mix(out, hair, 0.9 * line(z, brow, 0.05, 0.06) * step(a, 5, 9) * (1 - step(a, 30, 37)))
    # The beard: soft at its edge, along the jaw and round the mouth, and open over the lips.
    strands = noise(202, u, v, 70, 16)
    edge = 34.05 + 0.95 * step(a, 26, 62) + 0.07 * strands
    beard = 1 - step(z, edge - 0.22, edge + 0.28)
    beard = np.maximum(beard, line(z, 34.22 - 0.0008 * a**2, 0.09, 0.13) * (1 - step(a, 15, 22)))
    beard = beard * step(z, 32.2, 32.7)
    lips = line(z, 33.93, 0.08, 0.08) * (1 - step(a, 8, 14))
    out = mix(out, lit(hair, 1.12 + 0.28 * strands + 0.12 * noise(203, u, v, 24, 9)), 0.88 * beard * (1 - lips))
    out = mix(out, rgb("a5604c"), 0.8 * lips)
    out = mix(out, rgb("4a261c"), 0.85 * line(z, 33.95 - 0.0003 * a**2, 0.012, 0.035) * (1 - step(a, 9, 15)))
    return mix(out, hair, step(z + 0.05 * strands, 36.25, 36.5))


def skullcap(fig, level, frame, tone):
    """A round iron cap without a brim: hammered iron over a riveted band, with one rib up the front."""
    rows = [(2.1, -0.48), (2.38, -0.45), (2.43, -0.40), (2.43, 0.26), (2.33, 0.31), (2.24, 0.95), (1.95, 1.7), (1.45, 2.3), (0.75, 2.75), (0, 2.95)]
    pick = [range(10), (0, 1, 3, 5, 6, 7, 9), (1, 4, 6, 9)][level]
    rows = np.array(rows)
    far = np.r_[0, np.cumsum(np.hypot(*np.diff(rows, axis=0).T))]
    far = far / far[-1]

    def paint(u, v):
        beaten = noise(97, u, v, 26, 15) * step(1 - v, 0, 0.35)
        out = lit(rgb(tone), 1 + 0.07 * beaten + 0.06 * noise(98, u, v, 7, 5) * step(1 - v, 0, 0.35))
        out = lit(out, 1 + 0.30 * line(np.cos(2 * np.pi * (u - 0.38)), 1, 0.02, 0.4) * line(v, 0.6, 0.05, 0.25) - 0.22 * line(v, far[4], 0.0, 0.16))
        for e, k in ((far[4] + 0.004, 0.4), (far[2] + 0.004, 0.5)):
            out = mix(out, lit(rgb(tone), k), 0.7 * line(v, e, 0.004, 0.014))
        rivet = np.hypot((u * 14 % 1 - 0.5) * 1.1, (v - (far[2] + far[3]) / 2) * 5.4)
        out = mix(out, lit(rgb(tone), 0.5), 0.6 * line(rivet, 0.17, 0.02, 0.06))
        return mix(out, lit(rgb(tone), 1.45), 1 - step(rivet, 0.09, 0.15))
    part = fig.lathe("cap", frame, [rows[k] for k in pick], (24, 14, 8)[level], B["Head"], paint, 120, lambda t, a, x, y, h: (x, y * 1.06, h), (15, 6.5), far[list(pick)])
    outward(part, frame[0])
    if level < 2:  # The rib, from the brow over the crown to the nape.
        o, _, ahead, up = frame
        over = rows[4:] if level == 0 else rows[[4, 6, 8, 9]]
        over = np.r_[over, over[-2::-1] * [-1, 1]]
        line_ = o + over[:, :1] * 1.06 * ahead + over[:, 1:] * up
        fig.rod("rib", line_, np.tile([[0.17, 0.11]], (len(over), 1)), 4, B["Head"], steel(tone, 99, wear=0.12), 130, up, (0.8, 9))


def sleeve(fig, level, arm, s, reach, paint, gloss=0):
    """A sleeve in one piece with its shoulder: it comes out of the body level, turns at the joint and follows the arm to t 1.75."""
    near = arm.a + unit((fig.K["neck_01"] - arm.a) * [1, 1, 0]) * 2.4 + Z * 0.15
    over = arm.a + Z * 0.35
    k = np.linspace(0, 1, (6, 4, 3)[level])[:, None]
    bend = (1 - k) ** 2 * near + 2 * k * (1 - k) * over + k**2 * arm.place(0.4)
    ts = np.r_[(-0.5 + 0.9 * k[:, 0]), np.linspace(0.4, 1.75, (11, 6, 4)[level])[1:]]
    P = np.r_[bend, arm.place(ts[len(k):])]
    crease = 1 + (0.03 * np.cos(13 * ts) if level == 0 else 0)
    shares = fig.shares_at(arm, 0.5)[None] * step(ts, -0.3, 0.4)[:, None]
    arms = arm.shares(np.maximum(ts, 0.4))
    shares = np.where(ts[:, None] < 0.4, shares, arms)
    shares[:, B["spine_03"]] = 0
    shares[:, B["spine_03"]] = 1 - shares.sum(1)
    fig.rod(f"sleeve_{s}", P, reach(ts) * crease, (12, 7, 5)[level], shares[:, None], paint, gloss)


def strap(fig, level, skirt, many):
    """The end of his belt, hanging over the surcoat it is tied across."""
    r, c, us, vs = skirt.shape
    P, S = skirt.p.reshape(r, c, 3), skirt.hang.reshape(r, c, -1)
    N = skirt.n.reshape(r, c, 3)
    at_v, at_u = np.linspace(0.0, 0.47, 6 if level == 0 else 3), np.array([0.052, 0.085])
    def pick(A):
        i = np.interp(at_v, vs, np.arange(r))
        j = np.interp(at_u, us, np.arange(c))
        a, b = np.minimum(i.astype(int), r - 2), np.minimum(j.astype(int), c - 2)
        f, g = (i - a)[:, None, None], (j - b)[None, :, None]
        return (A[a][:, b] * (1 - f) + A[a + 1][:, b] * f) * (1 - g) + (A[a][:, b + 1] * (1 - f) + A[a + 1][:, b + 1] * f) * g
    out = unit(pick(N))
    fig.grid("strap", pick(P) + out * 0.22, pick(S), leather("5f3a22", 8), (1, 5), pick(P) - out, 30)


def pikeman():
    d, q = unit((0.06, 0.60, 0.80)), np.array([-4.7, -0.6, 19.4])
    wide = 9.8
    r_aim, l_aim = (-1.5, -1.0, -6.0), (1.5, 0.5, -6.5)
    fig = Figure("pikeman", SOURCE, 20, {"head": (4, 0, -24)}, {"r": (q, d, r_aim, 0.42), "l": (q + d * wide, d, l_aim, 0.42)})
    BLUE, BROWN, TONE = "5d7387", "6d4c30", "72777e"
    for level in range(3):
        base(fig, level)
        fig.keep(level, lambda lo, hi, b: b == 6 and hi[2] < 38, move=fig.lean["Head"], hang=B["Head"], anew=("face", unwrap, face, (13, 13)))
        hood(fig, level, (1.23, -0.6, 0), (-0.17, 0.985, 0), COIF, mail_of(30, 74, 5))
        skullcap(fig, level, hat_frame(fig, (1.26, -0.78, 36.95), (-0.17, 0.985), 9), TONE)
        many = (26, 16, 10)[level]
        legs = {s: Limb(fig, ("pelvis", f"thigh_{s}", f"calf_{s}", f"foot_{s}"), fig.toe[s]) for s in "lr"}
        hose = table([(0.0, 1.7), (0.15, 2.15), (0.5, 2.05), (0.85, 1.62), (1.0, 1.6), (1.15, 1.45), (1.35, 1.52), (1.6, 1.2), (1.9, 0.95)])
        # The surcoat: a loose body, wide at the neck and without sleeves, and a skirt that is open in front over the mail shirt.
        rows = [(31.1, 3.1, 2.7, 2.5), (30.5, 3.95, 3.15, 3.0), (29.6, 4.55, 3.5, 3.3), (28.0, 4.55, 3.75, 3.4), (26.0, 4.5, 3.85, 3.4), (24.2, 4.35, 3.75, 3.35), (22.7, 3.85, 3.35, 3.05)]
        rows = np.array(rows if level == 0 else [rows[k] for k in ((0, 1, 2, 4, 6) if level == 1 else (0, 2, 6))])
        scoop = lambda P, a, z, mid: P - Z * (1.5 * step(z, 29.8, 31.1)[:, None] * np.maximum(np.cos(a), 0) ** 2)[..., None]
        fig.shell("bodice", rows, many, wool(BLUE, 21), None, shape=scoop, vs=(31.1 - rows[:, 0]) / 8.4)
        rows = np.array([(22.6, 3.85, 3.35, 3.05), (21.2, 4.35, 3.85, 3.6), (19.2, 4.95, 4.45, 4.25), (17.0, 5.4, 4.95, 4.75), (14.8, 5.75, 5.3, 5.1), (12.9, 6.0, 5.55, 5.35)])
        rows = rows if level == 0 else rows[[0, 2, 3, 5]] if level == 1 else rows[[0, 2, 5]]
        mid, down = fig.spine(rows[:, 0])[0], (22.6 - rows[:, 0]) / 9.7
        over = lambda room, n: lambda P: fig.clear(P, mid[:n], [(legs[s], lambda t, a: hose(t)) for s in "lr"], room)

        def hangs(P, a, z, mid):
            fold = (0.0 if level == 2 else 0.24) * np.cos(8 * a)[None] * down[:, None]
            apart = 1.25 * (step(down, 0.12, 1) * 1.0)[:, None] * step(np.cos(a), 0.72, 1) * np.where(a < np.pi, 1, -1)
            return P + fold[..., None] * unit((P - mid[:, None]) * [1, 1, 0]) + apart[..., None] * fig.spine(z)[1][:, None]
        skirt = fig.shell("surcoat", rows, many, wool(BLUE, 24, True), None, shape=hangs, lift=over(0.75, len(rows)), drop=1.5, slit=True, vs=down, double=level < 2)
        inner = rows[1:-1] - [0, 0.45, 0.45, 0.45] if level < 2 else rows[1:] - [-1.5, 0.45, 0.45, 0.45]
        mids = fig.spine(inner[:, 0])[0]
        fig.shell("mail", inner, (10, 7, 4)[level], MAIL, None, 60, half=1.3, lift=lambda P: fig.clear(P, mids, [(legs[s], lambda t, a: hose(t)) for s in "lr"], 0.3), drop=1.5)
        belt = [(23.1, 3.95, 3.45, 3.15), (23.0, 4.15, 3.65, 3.35), (22.2, 4.15, 3.65, 3.35), (22.1, 3.95, 3.45, 3.15)]
        fig.shell("belt", belt[1:3] if level else belt, (20, 12, 8)[level], leather("5f3a22", 7, True, 0.5), None, 30)
        if level < 2:
            strap(fig, level, skirt, many)
        for s in "lr":
            leg = legs[s]
            ts = np.linspace(0.05, 1.9, (13, 8, 5)[level])
            fig.tube(f"hose_{s}", leg, ts, lambda t, a: hose(t) * (1 + (0.025 * np.cos(17 * t + 2 * np.cos(a)) if level == 0 else 0)), (12, 8, 5)[level], cloth(BROWN, 9, 3, 0.17))
            top = table([(1.66, 1.42), (1.72, 1.4), (1.85, 1.2), (2.06, 1.2)])
            fig.tube(f"ankle_{s}", leg, [1.66, 1.72, 1.85, 2.06] if level == 0 else [1.68, 2.06], lambda t, a: top(t) * (1 + 0.12 * np.cos(a) * step(1.8 - t, 0, 0.14)), (12, 7, 5)[level], leather("4f3120", 14), double=level == 0)
            fig.shoe(s, level, leather("553420", 13), 1.32, (0.75, 0.75), 0.95, 2.8)
            arm = Limb(fig, ("spine_03", f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}"))
            sleeve(fig, level, arm, s, table([(-0.5, 1.5), (-0.2, 1.8), (0.1, 1.88), (0.4, 1.78), (0.8, 1.6), (1.0, 1.62), (1.3, 1.5), (1.75, 1.15)]), SLEEVE, 60)
            cuff = table([(1.42, 1.6), (1.5, 1.54), (1.8, 1.12), (2.05, 0.92)])
            fig.tube(f"cuff_{s}", arm, [1.42, 1.5, 1.65, 1.85, 2.05] if level == 0 else [1.42, 1.8, 2.05] if level == 1 else [1.42, 2.05], lambda t, a: cuff(t), (12, 8, 5)[level], leather("6b432a", 63, True), None, 20, double=level == 0)
            fig.fist(s, level, glove, leather("6b432a", 65), 20)
        shaft(fig, level, q, d, 20.5, 46.0, 0.40, wood("a87442", 3, [(0.0, 0.02, "77797c"), (0.93, 1.0, "85898f")]), (6.0, 0.72))
        fig.end_level()

    hands, make, walk = pikework(fig, q, d, wide, out=(-0.8, -0.5, 0.4), aslant=(0.03, -0.04, -0.05))

    # The rear hand drives the pike through the front one, off the back foot. The front foot stamps as the point arrives.
    strike = {
        "at": {0: q, 0.10: (-4.6, -3.0, 21.4), 0.21: (-4.9, -6.4, 22.6), 0.35: (-3.7, 2.7, 24.0), 0.42: (-3.7, 3.0, 23.9), 0.60: (-3.9, -1.3, 22.6), 0.80: (-4.6, -1.0, 20.4), 1: q},
        "to": {0: d, 0.10: (0.05, 0.9, 0.42), 0.21: (0.0, 1, 0.05), 0.35: (0.0, 1, 0.015), 0.42: (0, 1, 0.0), 0.60: (0.03, 1, 0.12), 0.80: (0.05, 0.75, 0.62), 1: d},
        "slide": {0: wide, 0.21: 12.2, 0.35: 5.2, 0.42: 4.9, 0.50: 5.4, 0.62: 9.4, 0.85: wide, 1: wide},
        "elbow_r": {0: (0, 0, 0), 0.1: (0, 0, 0), 0.26: (-8, -11, 3), 0.5: (-8, -11, 3), 0.68: (0, 0, 0), 1: (0, 0, 0)},  # Behind his hand, clear of the shaft.
        "aim_r": {0: (0, 0, 0), 0.05: (0, 0, 0), 0.2: (-1.5, 1, 7), 0.6: (-1.5, 1, 7), 0.8: (0, 0, 0), 1: (0, 0, 0)},
        "shift": {0: (0, 0, 0), 0.19: (0, -2.0, -0.9), 0.34: (0, 2.3, -2.0), 0.42: (0, 2.5, -2.1), 0.64: (0, -0.5, -0.5), 1: (0, 0, 0)},
        "hips": {0: (0, 0, 0), 0.18: (0, 0, 8), 0.32: (-3, 0, -22), 0.42: (-3, 0, -23), 0.66: (0, 0, 3), 1: (0, 0, 0)},
        "waist": {0: (0, 0, 0), 0.20: (4, 0, 12), 0.35: (-12, 0, -30), 0.43: (-12, 0, -31), 0.64: (0, 0, 4), 1: (0, 0, 0)},
        "head": {0: (0, 0, 0), 0.20: (-3, 0, -18), 0.35: (10, 0, 40), 0.43: (10, 0, 40), 0.68: (0, 0, -5), 1: (0, 0, 0)},
        "foot_l": {0: (0, 0, 0), 0.12: (0, 0, 0), 0.24: (0, 0.2, 1.3), 0.33: (0, 1.5, 0), 0.60: (0, 1.5, 0), 0.70: (0, 0.7, 0.7), 0.80: (0, 0, 0), 1: (0, 0, 0)},
        "heel_r": {0: 0, 0.2: 0, 0.34: 34, 0.44: 34, 0.6: 0, 1: 0},
    }  # fmt: skip
    # The point is the heavy end. His front hand is thrown open, the pike tips over his rear hand and drags it down, the point strikes the
    # ground, and only then do his fingers open and the butt drop. It goes out past his right leg before that knee comes up under it.
    lies = lambda rise, right: (-np.sin(np.radians(right)) * np.cos(np.radians(rise)), np.cos(np.radians(right)) * np.cos(np.radians(rise)), np.sin(np.radians(rise)))  # Which way it points: degrees up, and to his right.
    down = {
        "at": {0: q, 0.08: (-5.3, -1.5, 19.2), 0.18: (-6.3, -3.2, 19.0), 0.30: (-7.0, -5.4, 17.8), 0.42: (-7.5, -7.6, 15.2), 0.54: (-7.7, -9.9, 10.4), 0.68: (-9.6, -11.4, 1.6), 0.76: (-9.9, -11.4, 2.1), 0.84: (-10.0, -11.4, 1.6), 1: (-10.0, -11.4, 1.6)},
        "to": {0: d, 0.08: lies(52, -3), 0.18: lies(46, 3), 0.30: lies(33, 9), 0.42: lies(14, 13), 0.54: lies(-11.5, 16), 0.68: lies(-0.6, 16), 0.76: lies(0.6, 16), 0.84: lies(0, 16), 1: lies(0, 16)},
        "slide": {0: wide, 1: wide},
        "let_l": {0: 0, 0.1: 0, 0.38: 1, 1: 1},
        "to_l": {0: (4.5, 7, 24), 0.4: (9.0, 6.0, 30), 0.72: (10.5, 1.0, 26), 1: (10.5, 0.6, 25.5)},
        "turn_l": {0: (0, 0, 0), 0.4: (0, 30, 0), 1: (30, 60, 0)},
        "let_r": {0: 0, 0.54: 0, 0.70: 1, 1: 1},
        "to_r": {0: (-8.4, -2.0, 22.5), 1: (-8.4, -2.0, 22.5)},
        "turn_r": {0: (-79, 116, -43), 1: (-79, 116, -43)},  # As his hand lay on the shaft, or it would flip over as it lets go.
        "shift": {0: (0, 0, 0), 0.14: (0, -1.2, -0.6), 0.42: (-0.3, -2.8, -6.6), 0.70: (-0.6, -3.4, -12.7), 0.78: (-0.6, -3.4, -12.3), 0.86: (-0.6, -3.4, -12.7), 1: (-0.6, -3.4, -12.7)},
        "hips": {0: (0, 0, 0), 0.14: (8, 0, 6), 0.42: (28, 0, 14), 0.72: (76, 0, 26), 1: (76, 0, 26)},
        "waist": {0: (0, 0, 0), 0.12: (14, 0, 6), 0.42: (-10, 0, 10), 0.72: (8, 0, 4), 1: (8, 0, 4)},
        "head": {0: (0, 0, 0), 0.12: (-20, 0, 0), 0.42: (-16, 6, 0), 0.74: (10, 12, 14), 1: (6, 14, 16)},
        "foot_r": {0: (0, 0, 0), 0.15: (0, 0, 0), 0.45: (-1.3, 7.6, 0), 0.72: (-1.6, 9.5, -0.6), 1: (-1.6, 9.5, -0.6)},
        "tilt_r": {0: (0, 0, 0), 0.15: (0, 0, 0), 0.72: (52, 0, 0), 1: (52, 0, 0)},
        "foot_l": {0: (0, 0, 0), 0.4: (0, 0, 0), 0.72: (0.8, 1.2, 0), 1: (0.8, 1.2, 0)},
        "ahead": {0: 0, 0.25: 12, 1: 12},
    }  # fmt: skip
    return finish(fig, fig.march(walk), fig.clip(STRIKE, strike, make("strike")), fig.clip(FALL, down, make("fall"), steady=True), [WEAPON], 18.0)


def pikework(fig, q, d, wide, out=(0, 0, 0), aslant=(0, 0, 0)):
    """Rows for a man with both hands on one shaft: his right at q, his left farther along it by the key `slide`.
    The key `aim_r` brings his right wrist round the shaft to the side his elbow is on, or the shaft would cut the forearm.
    On the walk his right hand is moved by `out` and the shaft leans by `aslant`, clear of the leg that swings."""
    fig.carry = {"out": out, "aslant": aslant}
    def hands(slide, aim=(0, 0, 0)):
        def hand(s, far, aim):
            return lambda m, w: fig.grip(s, at(w[WEAPON], q + d * far), w[WEAPON][:, :3] @ d, m["spine_03"], aim)
        return {"r": hand("r", 0.0, aim), "l": hand("l", slide, (0, 0, 0))}

    def make(name):
        def row(t, k):
            both = hands(float(k["slide"][0]), k.get("aim_r", (0, 0, 0)))
            for s in "lr":
                if f"let_{s}" in k:
                    both[s] = letting(fig, s, both[s], k)
            return fig.pose(k, both, {WEAPON: upright(k["at"], k["to"], d, q)}, f"{name} {t:.2f}")
        return row

    def walk(m):
        chest = m["spine_03"]
        way = unit(d * 0.6 + chest[:, :3] @ d * 0.4 + fig.carry["aslant"])
        pike = upright(fig.carry["out"] + at(chest, q) * 0.8 + (q + at(m["pelvis"], fig.K["pelvis"]) - fig.K["pelvis"]) * 0.2, way, d, q)
        return fig.row(m, {"ahead": 12}, hands(wide - 1.0), {WEAPON: pike}, "march")
    return hands, make, walk


def letting(fig, s, hold, k):
    """A hand that lets go: from its hold to a place that goes with his chest."""
    return lambda m, w: between(hold(m, w), fig.free(s, m, k[f"to_{s}"], k[f"turn_{s}"]), float(k[f"let_{s}"][0]), fig.hold[s][0])


def finish(fig, walk, strike, fall, held, scale):
    """Rows and clips together: the stance first, then walk, strike and fall. `idle.py` adds the standing clip."""
    still = np.tile(np.eye(3, 4), (1, fig.bones, 1, 1))
    for name, clip in (("strike", strike[[0, -1]]), ("fall", fall[:1])):
        off = np.abs(clip - still).max()
        if off > 1e-6:
            raise ValueError(f"{fig.name}: the {name} starts or ends {off:.4f} from his stance")
    old = fig.listed["clips"]["march"]
    clips = {"march": {**old, "first": 1, "count": len(walk)}, "strike": {"first": 1 + len(walk), "count": len(strike), "hit": 0.35, "seconds": 1.0},
             "fall": {"first": 1 + len(walk) + len(strike), "count": len(fall), "seconds": 0.7}}  # fmt: skip
    fig.save(np.concatenate([still, walk, strike, fall]), clips, held, scale)


def breastplate(tone):
    """Plate with a soft keel, a rolled neck, a line under the chest and a strap at each side."""
    def paint(u, v):
        out = steel(tone, 21, (0.04, 0.965), wear=0.11)(u, v)
        front = step(np.abs(u - 0.5), 0.27, 0.2)
        out = mix(out, lit(rgb(tone), 1.5), 0.5 * front * line(u, 0.5, 0.002, 0.012))
        out = mix(out, lit(rgb(tone), 0.62), 0.45 * front * line(u, 0.516, 0.002, 0.012))
        low = 0.68 + 0.9 * (u - 0.5) ** 2
        out = mix(out, lit(rgb(tone), 0.45), 0.7 * front * line(v, low, 0.004, 0.014))
        out = mix(out, lit(rgb(tone), 1.4), 0.6 * front * line(v, low - 0.02, 0.004, 0.012))
        for q in (0.27, 0.73):
            out = mix(out, lit(rgb(tone), 0.4), 0.8 * line(u, q, 0.002, 0.006))
        for q in (0.37, 0.63):  # The straps that come over the shoulders.
            strap = line(u, q + 0.05 * np.sign(q - 0.5) * v, 0.013, 0.004) * (v < 0.3)
            out = mix(out, lit(rgb("6b4228"), 1 + 0.1 * noise(8, u, v, 60, 30)), strap)
            out = mix(out, rgb("cfa65a"), strap * line(v, 0.27, 0.018, 0.008))
        return out
    return paint


# --- Reisläufer ---------------------------------------------------------------------------


def slashes(many, base, slit, first=0.1, last=0.9, seed=1, rows=1):
    """Cloth cut open in upright slits, pointed at both ends, with the shirt drawn out of them."""
    def paint(u, v):
        t = (v - first) / (last - first) * rows
        turn = u * many + 0.5 * (np.floor(t) % 2)
        x = np.abs(turn % 1 - 0.5) * 2
        inside = (t > 0) & (t < rows)
        wide = 0.40 * np.sqrt(np.sin(np.pi * np.clip(t % 1, 0, 1))) * inside
        into = wide - x
        fold = np.sin(2 * np.pi * (v * 9 + u * 3)) * 0.05
        out = mix(lit(rgb(base), 0.90 + 0.18 * step(np.abs(into), 0, 0.45) + 0.09 * noise(seed, u, v, 16, 7)),
                  lit(rgb(slit), 0.98 + fold + 0.1 * step(into, 0.05, 0.3)), step(into, -0.02, 0.05))
        return lit(out, 1 - 0.5 * np.exp(-((into / 0.09) ** 2)) * (wide > 0.05))
    return paint


def plume(colour, tip=None):
    """An ostrich feather: a pale rib, and barbs that sweep outward from it."""
    def paint(u, v):
        x = np.abs(np.sin(2 * np.pi * u))
        barb = np.sin(2 * np.pi * (v * 26 + 1.6 * x + 0.5 * noise(3, u, v, 6, 20)))
        out = lit(rgb(colour), 1.0 + 0.15 * barb + 0.1 * noise(4, u, v, 9, 14) - 0.18 * step(x, 0.7, 1))
        if tip:
            out = mix(out, lit(rgb(tip), 1 + 0.15 * barb), step(v, 0.7, 0.95))
        return mix(out, lit(rgb(colour), 1.3), 0.5 * line(x, 0, 0.04, 0.1))
    return paint


def scabbard(fig, level, top, way, long, bone, colour="4a2e1e", guard=True):
    """A sword or a long knife at the belt: its sheath, guard and grip."""
    way, n = unit(way), (7, 5, 4)[level]
    fig.rod("sheath", [top, top + way * long * 0.96, top + way * long], [(0.46, 0.24), (0.32, 0.2), (0.08, 0.08)], n, bone, leather(colour, 23), up=X, size=(1.6, 9))
    if guard:
        fig.rod("hilt", [top - way * t for t in (0, 0.25, 0.3, 1.7, 1.75, 2.25, 2.3)][:: 1 if level == 0 else 2], [0.3, 0.3, 0.2, 0.17, 0.33, 0.3, 0.05][:: 1 if level == 0 else 2], n, bone,
                lambda u, v: np.where(((v > 0.16) & (v < 0.74))[..., None], lit(rgb("5a3a28"), 1 + 0.25 * np.sin(v * 90)), lit(rgb("b9a06a"), 1.05)), 60, size=(1.4, 3))  # fmt: skip
        side = unit(np.cross(way, X))
        if level < 2:
            fig.rod("cross", [top - way * 0.15 + side * t for t in (-1.05, 0, 1.05)], [0.13, 0.16, 0.13], 5, bone, steel("a3946a", 24), 100, size=(1, 2))


def reislaufer():
    d = unit((-0.085, -0.07, 1.0))
    foot = np.array([-1.7, 5.9, STONE + 0.05])
    q, wide = foot + d * 20.0, 7.2
    fig = Figure("reislaufer", SOURCE, 20, {"head": (4, 0, 6)}, {"r": (q, d, (-2.5, -0.5, -6.5), 0.42), "l": (q + d * wide, d, (3.5, 1.0, -5.0), 0.42)})
    RED, YELLOW, BLUE, CREAM, TONE = "a63427", "cb9330", "3a4d6b", "e6dcc4", "9da3ab"
    tones = {"l": RED, "r": YELLOW}
    for level in range(3):
        base(fig, level)
        # His face and hair; the hat is new.
        fig.keep(level, lambda lo, hi, b: b == 6 and hi[2] < 41, move=fig.lean["Head"], hang=B["Head"])
        n = (22, 14, 9)[level]
        beret(fig, level, hat_frame(fig, (0.55, -1.35, 38.55), (0.42, 0.9), 17), RED, CREAM, YELLOW, BLUE)
        rows = [(33.9, 2.1, 1.8, 2.0), (33.2, 3.3, 2.6, 2.7), (32.3, 3.5, 2.9, 2.9), (31.0, 3.6, 3.1, 3.0)]
        fig.shell("doublet", rows if level < 2 else rows[::3], n, cloth(RED, 15, 6, 0.1), B["spine_03"])
        rows = [(32.3, 3.35, 3.35, 3.3), (31.4, 4.05, 3.8, 3.5), (29.8, 4.45, 4.3, 3.65), (28.0, 4.35, 4.35, 3.5), (26.2, 3.85, 3.75, 3.2), (24.8, 3.7, 3.35, 3.05)]
        rows = rows if level == 0 else [rows[k] for k in ((0, 1, 3, 5) if level == 1 else (0, 2, 5))]
        stiff = np.zeros(20)
        stiff[[B["spine_03"], B["spine_02"]]] = 0.8, 0.2
        fig.shell("breast", rows, n, breastplate(TONE), stiff, 145, vs=(32.3 - np.array(rows)[:, 0]) / 7.5)
        ring = [(35.2, 1.75, 1.55, 1.75), (34.9, 1.95, 1.75, 1.95), (34.3, 1.75, 1.6, 1.8), (33.6, 2.3, 2.0, 2.2)]
        frill = lambda P, a, z, mid: P + (0.09 * np.cos(15 * a)[None] * np.array([1, 1, 0.2, 0])[: len(P), None])[..., None] * unit(P - mid[:, None])
        fig.shell("shirt", ring if level == 0 else ring[::3], (30, 10, 6)[level], stripes(15, CREAM, "cfc3a6", 0.75, 9), B["neck_01"], shape=frill if level == 0 else None)
        belt = [(25.1, 3.75, 3.4, 3.1), (25.0, 3.95, 3.6, 3.3), (24.2, 4.0, 3.65, 3.4), (24.1, 3.8, 3.45, 3.2)]
        fig.shell("belt", belt[1:3] if level else belt, (18, 12, 8)[level], leather("5f3a22", 7, True, 0.5), None, 30)
        rows = [(24.6, 3.7, 3.35, 3.1), (23.0, 4.1, 3.5, 3.5), (21.0, 4.5, 3.4, 3.7), (19.2, 4.3, 2.9, 3.3), (18.3, 2.6, 1.6, 2.0)]

        def parted(u, v):
            left, right = slashes(9, RED, CREAM, 0.05, 1.3, 31)(u, v), slashes(9, YELLOW, CREAM, 0.05, 1.3, 32)(u, v)
            return lit(mix(right, left, step(u, 0.497, 0.503) * (u < 0.999)), 1 - 0.4 * line(u, 0.5, 0.002, 0.008))
        fig.shell("seat", rows if level == 0 else rows[::2], n, parted, None)
        if level < 2:  # The codpiece, padded and tied with points.
            mid, _, ahead = fig.spine(np.array([20.4]))
            o, f = mid[0], ahead[0]
            fig.rod("cod", [o + f * 2.4 - Z * 1.5, o + f * 3.3 - Z * 1.0, o + f * 3.95 + Z * 0.1, o + f * 4.0 + Z * 1.0, o + f * 3.4 + Z * 1.6], [0.3, 0.8, 0.95, 0.75, 0.15], (8, 6)[level], B["pelvis"], slashes(4, BLUE, CREAM, 0.15, 0.85, 33), up=f, size=(5, 4))
        for s in "lr":
            leg, tone = Limb(fig, ("pelvis", f"thigh_{s}", f"calf_{s}", f"foot_{s}"), fig.toe[s]), tones[s]
            hose = table([(-0.05, 1.8), (0.12, 2.6), (0.4, 3.0), (0.7, 2.75), (0.88, 1.75), (0.95, 1.6)])
            fig.tube(f"hose_{s}", leg, np.linspace(-0.05, 0.95, (9, 6, 4)[level]), lambda t, a: hose(t) * (1 + (0.04 * np.cos(9 * a) if level == 0 else 0)), (18, 11, 6)[level], slashes(9, tone, CREAM, 0.08, 0.93, 34))
            shin = table([(0.85, 1.6), (1.0, 1.5), (1.25, 1.62), (1.5, 1.5), (1.8, 1.05), (2.06, 1.0)])
            fig.tube(f"shin_{s}", leg, np.linspace(0.85, 2.06, (10, 6, 4)[level]), lambda t, a: shin(t) * (1 - 0.1 * np.cos(a) * step(t, 1.15, 1.5)), (11, 7, 5)[level], slashes(5, tone, CREAM, 0.27, 0.62, 35))
            tie = table([(0.9, 1.62), (0.93, 1.85), (1.03, 1.85), (1.06, 1.62)])
            fig.tube(f"garter_{s}", leg, [0.9, 0.93, 1.03, 1.06] if level == 0 else [0.92, 1.05], lambda t, a: tie(t), (12, 8, 5)[level], cloth(BLUE, 36, 8, 0.1), fig.shares_at(leg, 0.98))
            fig.shoe(s, level, slit_shoe, 1.6, (0.95, 0.72), 0.95, 2.55)
            arm = Limb(fig, ("spine_03", f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}"))
            up = table([(-0.34, 0.02), (-0.28, 1.1), (-0.08, 2.0), (0.25, 2.5), (0.55, 2.45), (0.82, 1.75), (0.94, 1.45)])
            fig.tube(f"sleeve_{s}", arm, [-0.34, -0.28, -0.08, 0.12, 0.32, 0.52, 0.7, 0.84, 0.94] if level == 0 else [-0.34, -0.12, 0.25, 0.6, 0.94] if level == 1 else [-0.34, 0.25, 0.94],
                     lambda t, a: up(t) * (1 + (0.045 * np.cos(8 * a) if level == 0 else 0)), (16, 10, 6)[level], slashes(8, tone, CREAM, 0.2, 0.94, 37))  # fmt: skip
            low = table([(0.98, 1.4), (1.12, 1.85), (1.38, 2.0), (1.62, 1.7), (1.8, 1.05)])
            fig.tube(f"forearm_{s}", arm, np.linspace(0.98, 1.8, (7, 5, 3)[level]), lambda t, a: low(t) * (1 + (0.05 * np.cos(7 * a) if level == 0 else 0)), (14, 9, 6)[level], slashes(7, YELLOW if s == "l" else RED, CREAM, 0.08, 0.92, 38))
            tie = table([(0.88, 1.5), (0.92, 1.68), (1.02, 1.68), (1.06, 1.5)])
            fig.tube(f"band_{s}", arm, [0.88, 0.92, 1.02, 1.06] if level == 0 else [0.9, 1.05], lambda t, a: tie(t), (11, 7, 5)[level], cloth(BLUE, 39, 8, 0.1), fig.shares_at(arm, 0.97))
            cuff = table([(1.76, 1.0), (1.86, 1.0), (1.95, 1.4), (2.0, 1.3)])
            fig.tube(f"cuff_{s}", arm, [1.76, 1.86, 1.95, 2.0] if level == 0 else [1.76, 1.9, 2.0] if level == 1 else [1.76, 2.0], lambda t, a: cuff(t) * (1 + (0.1 * np.cos(8 * a) * step(t, 1.86, 1.95) if level == 0 else 0)), (16, 8, 5)[level], stripes(8, CREAM, "cdc1a4", 0.7, 10), None)
            fig.tube(f"wrist_{s}", arm, [1.85, 2.0, 2.2] if level < 2 else [1.85, 2.2], lambda t, a: 0.74 + 0 * t, (8, 6, 4)[level], skin, B[f"hand_{s}"])
            fig.fist(s, level, skin, hand_back)
        side = fig.spine(np.array([24.0]))
        scabbard(fig, level, side[0][0] + side[1][0] * 4.3 + side[2][0] * 0.9 - Z * 0.4, side[2][0] * -0.95 - Z * 0.8 + side[1][0] * 0.35, 11.5, B["pelvis"])
        shaft(fig, level, q, d, 20.0, 41.0, 0.42, wood("a87442", 3, [(0.0, 0.02, "77797c"), (0.95, 1.0, "85898f")]), (6.4, 0.85))
        fig.end_level()
    hands, make, walk = pikework(fig, q, d, wide, out=(-0.8, 0.95, 1.1), aslant=(0.13, -0.1, -0.01))
    # He drops the pike level as his left hand runs out along it, then thrusts from the back foot like the Pikeman.
    strike = {
        "at": {0: q, 0.05: (-5.2, 3.9, 23.3), 0.1: (-5.9, 0.9, 23.4), 0.16: (-5.7, -1.5, 22.1), 0.22: (-6.6, -5.6, 25.4), 0.35: (-4.6, 3.4, 25.8), 0.43: (-4.6, 3.7, 25.7), 0.62: (-5.1, -1.0, 24.9), 0.7: (-5, -0.1, 24.6), 0.75: (-5.6, 1.5, 23.2), 0.8: (-6.7, 3.5, 23.3), 0.88: (-4.7, 3.9, 23.5), 1: q},
        "to": {0: d, 0.05: (0.14, 0.12, 1.08), 0.1: (0.22, 0.63, 0.87), 0.16: (0.13, 0.83, 0.3), 0.21: (0.05, 1, 0.06), 0.35: (0.04, 1, 0.0), 0.43: (0.04, 1, -0.01), 0.62: (0.04, 1, 0.2), 0.7: (0.09, 0.76, 0.51), 0.75: (0.16, 0.67, 0.72), 0.8: (0.11, 0.38, 0.98), 0.88: (-0.02, -0.02, 1.01), 0.93: d, 1: d},
        "slide": {0: wide, 0.1: 9.2, 0.21: 11.0, 0.35: 4.6, 0.43: 4.4, 0.53: 4.8, 0.65: 7.8, 0.75: 7.7, 0.85: wide, 1: wide},
        "knee_r": {0: (0, 0, 0), 0.08: (-0.9, -0.4, 0.5), 0.16: (1.5, -1.5, -0.5), 0.4: (0, 0, 0), 0.6: (0, 0, 0), 0.72: (0.3, -0.5, -0.7), 0.8: (0.4, 0.5, 0.2), 0.88: (0.7, 0.1, -0.4), 1: (0, 0, 0)},
        "elbow_r": {0: (0, 0, 0), 0.06: (0, 0, 0), 0.24: (-14, -11, 5), 0.5: (-14, -11, 5), 0.7: (0, 0, 0), 1: (0, 0, 0)},
        "aim_r": {0: (0, 0, 0), 0.05: (0, 0, 0), 0.17: (-1.5, 1, 7), 0.64: (-1.5, 1, 7), 0.8: (0, 0, 0), 1: (0, 0, 0)},
        "shift": {0: (0, 0, 0), 0.19: (-0.3, -1.6, -1.0), 0.34: (0.2, 2.6, -2.4), 0.43: (0.2, 2.8, -2.5), 0.66: (0, -0.2, -0.5), 1: (0, 0, 0)},
        "hips": {0: (0, 0, 0), 0.18: (0, 0, 20), 0.33: (-4, 0, -14), 0.43: (-4, 0, -15), 0.68: (0, 0, 6), 1: (0, 0, 0)},
        "waist": {0: (0, 0, 0), 0.20: (4, 0, 26), 0.35: (-12, 0, -30), 0.43: (-12, 0, -31), 0.66: (0, 0, 8), 1: (0, 0, 0)},
        "head": {0: (0, 0, 0), 0.20: (-2, 0, -26), 0.35: (12, 0, 42), 0.43: (12, 0, 42), 0.70: (0, 0, -6), 1: (0, 0, 0)},
        "foot_l": {0: (0, 0, 0), 0.10: (0, 0, 0), 0.23: (-0.6, 2.2, 1.5), 0.33: (-1.0, 3.8, 0), 0.60: (-1.0, 3.8, 0), 0.72: (-0.4, 1.8, 0.9), 0.84: (0, 0, 0), 1: (0, 0, 0)},
        "heel_r": {0: 0, 0.2: 0, 0.34: 36, 0.44: 36, 0.62: 0, 1: 0},
        "ahead": {0: 0, 0.08: 12, 0.85: 12, 1: 0},
    }  # fmt: skip
    down = collapse(fig, q, d, wide) | {  # The pike goes out past his right leg before the knee comes up under it.
        "at": {0: q, 0.08: (-5.4, 1.3, 24.5), 0.15: (-6.8, 2.6, 23.1), 0.2: (-7.3, 2.4, 23.4), 0.27: (-8.7, 1.8, 22.7), 0.34: (-9.9, -1.2, 17.3), 0.4: (-10.2, -3, 14.5), 0.55: (-9.2, -2.4, 7.4), 0.72: (-9.2, -1.2, 4), 1: (-9.2, -1.2, 4)},
        "to": {0: d, 0.08: (0.02, -0.17, 0.91), 0.15: (0.08, 0.1, 1.07), 0.2: (0.09, 0.21, 1.01), 0.27: (-0.02, 0.36, 0.97), 0.34: (-0.15, 0.55, 0.85), 0.4: (-0.26, 0.73, 0.74), 0.55: (-0.31, 0.96, 0.25), 0.74: (-0.2, 1.1, -0.02), 0.82: (-0.2, 1.1, 0.015), 1: (-0.2, 1.1, -0.02)},
        "to_r": {0: (-5.5, 3, 24), 0.45: (-6.9, 2.5, 25), 0.75: (-6.0, -1.5, 26.5), 1: (-6.0, -1.5, 26.5)},
    }  # fmt: skip
    return finish(fig, fig.march(walk), fig.clip(STRIKE, strike, make("strike")), fig.clip(FALL, down, make("fall"), steady=True), [WEAPON], 19.5)


def collapse(fig, q, d, wide):
    """A pikeman's fall: the blow throws him back, his knees give, he goes down on his back and his pike beside him."""
    low = 5.8 - fig.K["pelvis"][2]
    return {
        "at": {0: q, 0.15: q + [0.0, -1.3, 0.3], 0.4: (-7.0, -1.0, 14.5), 0.72: (-9.4, -2.6, 4.2), 1: (-9.4, -2.6, 4.2)},
        "to": {0: d, 0.15: unit(d + [-0.05, 0.1, 0]), 0.4: (-0.3, 0.6, 0.75), 0.74: (-0.3, 1, -0.02), 0.82: (-0.3, 1, 0.015), 1: (-0.3, 1, -0.02)},
        "slide": {0: wide, 1: wide},
        "let_l": {0: 0, 0.08: 0, 0.34: 1, 1: 1}, "let_r": {0: 0, 0.15: 0, 0.42: 1, 1: 1},
        "to_l": {0: (5, 6, 27), 0.4: (10.0, 4.0, 32), 0.72: (11.0, 0.5, 29), 1: (11.0, 0.2, 28.5)}, "turn_l": {0: (0, 0, 0), 0.4: (0, 30, 0), 1: (30, 60, 0)},
        "to_r": {0: (-5.5, 3, 24), 0.45: (-8.0, 2.5, 25), 0.75: (-9.5, -1.5, 25), 1: (-9.5, -1.5, 25)}, "turn_r": {0: (0, 0, 0), 1: (0, -30, 0)},
        "shift": {0: (0, 0, 0), 0.14: (0, -1.2, -0.6), 0.42: (-0.3, -2.6, low * 0.52), 0.70: (-0.6, -3.2, low), 0.78: (-0.6, -3.2, low + 0.4), 0.86: (-0.6, -3.2, low), 1: (-0.6, -3.2, low)},
        "hips": {0: (0, 0, 0), 0.14: (8, 0, 6), 0.42: (28, 0, 8), 0.72: (76, 0, 14), 1: (76, 0, 14)},
        "waist": {0: (0, 0, 0), 0.12: (14, 0, 6), 0.42: (-10, 0, 8), 0.72: (8, 0, 4), 1: (8, 0, 4)},
        "head": {0: (0, 0, 0), 0.12: (-20, 0, 0), 0.42: (-16, 6, 0), 0.74: (8, 12, 14), 1: (4, 14, 16)},
        "foot_r": {0: (0, 0, 0), 0.3: (0, 0, 0), 0.72: (-0.8, 8.5, -0.6), 1: (-0.8, 8.5, -0.6)}, "tilt_r": {0: (0, 0, 0), 0.3: (0, 0, 0), 0.72: (52, 0, 0), 1: (52, 0, 0)},
        "foot_l": {0: (0, 0, 0), 0.4: (0, 0, 0), 0.72: (0.8, 2.6, 0), 1: (0.8, 2.6, 0)},
        "ahead": {0: 0, 0.25: 12, 1: 12},
    }  # fmt: skip


def hand_back(u, v):
    out = lit(rgb("c98d68"), 1.02 + 0.07 * noise(4, u, v, 6, 6))
    return mix(out, rgb("a9694b"), 0.35 * line(v, 0.93, 0.02, 0.07))


def slit_shoe(u, v):
    """The broad low shoe of those years, cut open over the toes."""
    out = leather("5a3823", 14)(u, v)
    cut = (np.abs(u * 11 % 1 - 0.5) < 0.16) & (np.abs(v - 0.73) < 0.055) & (np.abs(u - 0.5) < 0.27)
    return np.where(cut[..., None], lit(rgb("b83c2c"), 0.95), out)


def beret(fig, level, frame, red, cream, yellow, blue):
    """A wide soft hat worn aslant: a pleated crown, a brim cut in tongues, and three plumes swept back over his left ear."""
    rows = [(2.0, -0.35), (3.7, -0.05), (4.0, 0.22), (3.82, 0.45), (2.75, 0.4), (2.85, 1.0), (2.45, 1.65), (1.3, 2.0), (0, 2.05)]
    pick = [range(9), (0, 2, 4, 6, 8), (0, 2, 5, 8)][level]

    def shape(t, a, x, y, h):
        r = np.hypot(x, y)
        out = step(r, 2.7, 4.2)
        notch = (0.06 * np.cos(8 * a) if level == 0 else 0) * out
        return x * (1 + notch), y * (1 + notch), h + out * (0.55 * np.sin(a) + 0.25 * np.cos(a)) + 0.12 * out * np.cos(3 * a)

    def paint(u, v):
        out = lit(rgb(red), 0.94 + 0.13 * noise(41, u, v, 12, 6) + (v > 0.6) * 0.16 * np.sin(2 * np.pi * 14 * u))
        slit = line(np.abs(u * 8 % 1 - 0.5), 0.5, 0.05, 0.04) * line(v, 0.36, 0.1, 0.05)
        out = mix(out, rgb(cream), slit)
        out = mix(out, lit(rgb(red), 1.4), 0.7 * line(v, 0.27, 0.012, 0.02))
        return lit(out, 0.5 + 0.5 * step(v, 0.1, 0.24) - 0.35 * line(v, 0.585, 0.01, 0.04))
    far = np.r_[0, np.cumsum(np.hypot(*np.diff(np.array(rows), axis=0).T))]
    part = fig.lathe("hat", frame, [rows[k] for k in pick], (24, 14, 8)[level], B["Head"], paint, 0, shape, (20, 9), (far / far[-1])[list(pick)])
    outward(part, frame[0])
    o, side, ahead, up = frame
    for k, (colour, tip, out, high, long, turn) in enumerate(((cream, None, 1.0, 3.0, 7.2, 0.10), (blue, None, 2.1, 2.2, 6.6, 0.42), (yellow, None, 0.1, 2.0, 6.4, -0.25))):
        root = o + side * (1.9 + 0.3 * k) + ahead * (1.3 - 0.4 * k) + up * 0.7
        way = unit(-ahead + side * turn)
        ts = np.linspace(0, 1, (9, 6, 4)[level])
        line_ = [root + way * long * (t - 0.12 * np.sin(np.pi * t)) + side * out * 0.5 * np.sin(np.pi * t) + up * (high * np.sin(np.pi * (0.12 + 0.88 * t) ** 0.85) - 1.5 * t**3) for t in ts]
        fat = table([(0, 0.2), (0.15, 0.62), (0.5, 0.98), (0.8, 0.9), (0.95, 0.5), (1, 0.12)])(ts)
        fig.rod(f"plume_{k}", line_, np.stack([fat, fat * 0.36], 1), (8, 6, 4)[level], B["Head"], plume(colour), up=up, size=(4.4, 8.5))


# --- Tagmatic Soldier ----------------------------------------------------------------------


def lamellar(tone, rows, many, straps=False, edge="8f2f22"):
    """Small upright plates laced in rows, each row over the one below, with a red cord along every row."""
    def paint(u, v):
        y = v * rows
        k = np.floor(y)
        t, x = y - k, (u * many + 0.5 * (k % 2)) % 1
        side = np.minimum(x, 1 - x)
        glint = 0.12 * noise(81, np.floor(u * many + 0.5 * (k % 2)) / many % 1, np.clip((k + 0.5) / rows, 0, 1), 37, 19)
        light = 0.92 + glint + 0.22 * line(t, 0.2, 0.05, 0.2) + 0.16 * line(x, 0.36, 0.03, 0.16) - 0.55 * line(side, 0, 0.03, 0.06) - 0.6 * line(t, 1, 0.05, 0.10) - 0.3 * line(t, 0, 0.02, 0.06)
        out = lit(rgb(tone), light)
        for q in (0.34, 0.66):
            out = mix(out, lit(rgb(tone), 0.28), 0.8 * (1 - step(np.hypot((x - q) * 1.0, (t - 0.62) * 1.5), 0.05, 0.10)))
        out = mix(out, lit(rgb(edge), 0.9 + 0.25 * np.sin(u * many * 4 * np.pi)), line(t, 0.93, 0.035, 0.02))
        if straps:  # Two shoulder straps and the band across the chest that an officer's paintings show.
            strap = np.maximum(line(np.abs(u - 0.5), 0.125, 0.011, 0.003) * (v < 0.62), line(v, 0.42, 0.028, 0.008))
            out = mix(out, lit(rgb("6d4327"), 1 + 0.15 * noise(82, u, v, 60, 40)), strap)
            out = mix(out, rgb("c79a4c"), 1 - step(np.hypot((np.abs(u - 0.5) - 0.125) * 26, (v - 0.42) * 11), 0.24, 0.32))
        return out
    return paint


def mail(u, v):
    """Rings in rows, each lying the other way."""
    y = v * 30
    k = np.floor(y)
    x = (u * 74 + 0.5 * (k % 2)) % 1
    r = np.hypot((x - 0.5) * 1.0, (y - k - 0.45) * 0.9)
    out = lit(rgb("7b8087"), 0.74 + 0.75 * line(r, 0.36, 0.06, 0.12) + 0.1 * noise(91, u, v, 15, 8))
    return mix(out, rgb("2f2d2d"), 0.75 * (1 - step(r, 0.10, 0.24)))


def hood(fig, level, middle=(0.8, 0.0, 0), ahead=(0.65, 0.76, 0), rows=CAPE, paint=mail):
    """A mail hood from under the helmet to the shoulders, open round the face. Its rows are (height, half width, depth, half opening in degrees)."""
    m = fig.lean["Head"]
    o, ahead = np.array(middle), unit(ahead)
    side = np.array([ahead[1], -ahead[0], 0])
    chest = fig.spine(np.array([30.0]))
    rows = rows if level == 0 else [rows[k] for k in ((0, 2, 3, 5, 7, 9) if level == 1 else (0, 2, 5, 9))]
    many, P, hang = (24, 15, 9)[level], [], []
    for z, wide, deep, open_ in rows:
        a = np.linspace(np.radians(open_), 2 * np.pi - np.radians(open_), many + 1)
        if open_ == 0:
            a[-1] = a[0]
        down = step(33.2 - z, 0, 2.6)
        head = m[:, :3] @ side, m[:, :3] @ ahead
        s_, f_ = unit(head[0] * (1 - down) + chest[1][0] * down), unit(head[1] * (1 - down) + chest[2][0] * down)
        c = at(m, o + Z * z) * (1 - down) + (chest[0][0] * [1, 1, 0] + Z * z) * down
        P.append(c + (wide * np.sin(a))[:, None] * s_ + (deep * np.cos(a))[:, None] * f_)
        w = np.zeros(fig.bones)
        w[B["Head"]], w[B["spine_03"]] = 1 - down, down
        hang.append(np.repeat(w[None], many + 1, 0))
    z = np.array(rows)[:, 0]
    mid = np.array(P).mean(1)
    fig.grid("hood", np.array(P), np.array(hang), paint, (22, 9), mid[:, None], 60, vs=(37.2 - z) / (37.2 - z[-1]), double=level == 0)


def spangen(fig, level, frame, tone="8f949b"):
    """A pointed helmet of four plates under brass bands, with a brass brow and a knob."""
    rows = [(2.5, -0.55), (2.86, -0.5), (2.9, 0.35), (2.78, 0.4), (2.62, 1.5), (2.12, 2.9), (1.3, 4.1), (0.45, 5.0), (0.3, 5.3), (0.36, 5.55), (0, 5.9)]
    pick = [range(11), (0, 1, 3, 5, 6, 7, 10), (1, 4, 6, 10)][level]
    far = np.r_[0, np.cumsum(np.hypot(*np.diff(np.array(rows), axis=0).T))]
    far = far / far[-1]

    def paint(u, v):
        out = steel(tone, 95, wear=0.13)(u, v)
        brass = lit(rgb("b98a3e"), 1.05 + 0.12 * noise(96, u, v, 30, 20))
        rib = line(np.abs(u * 4 % 1 - 0.5), 0.5, 0.075, 0.012) * (v > 0.2)
        out = mix(out, brass, np.maximum(rib, (v < far[3] + 0.012) | (v > far[7])))
        for e in (far[3] + 0.018, far[7] - 0.006):
            out = mix(out, lit(rgb(tone), 0.35), 0.7 * line(v, e, 0.003, 0.012))
        out = mix(out, lit(rgb(tone), 0.45), 0.6 * line(np.abs(np.abs(u * 4 % 1 - 0.5) - 0.415), 0, 0.006, 0.02) * (v > 0.22) * (v < far[7]))
        for y, k in ((0.13, 24), (0.36, 4), (0.52, 4)):
            out = mix(out, rgb("ecc67a"), 1 - step(np.hypot(((u * k + 0.5 * (k > 4)) % 1 - 0.5 + 0.5 * (k == 4)) % 1 * (18 / k) if k > 4 else np.minimum(u * k % 1, 1 - u * k % 1) * 4.5, (v - y) * 9), 0.10, 0.18))
        return out
    part = fig.lathe("helm", frame, [rows[k] for k in pick], (24, 14, 8)[level], B["Head"], paint, 130, lambda t, a, x, y, h: (x, y * 1.05, h), (18, 8.5), far[list(pick)])
    outward(part, frame[0])


def kite(fig, level, c, n, bone, high=(12.3, 13.4), wide=5.7, bend=0.045):
    """A long shield, round above and pointed below, bent about the arm; its board, its rim and the boss."""
    n = unit(n)
    side, tall = np.array([n[1], -n[0], 0]), Z * 1.0
    many, across = (13, 8, 5)[level], (9, 5, 3)[level]
    ys = np.concatenate([high[0] * np.cos(np.linspace(0, np.pi / 2, many // 2 + 1))[:-1], -high[1] * np.linspace(0, 1, many - many // 2)])
    half = lambda y: np.where(y > 0, np.sqrt(np.maximum(1 - (y / high[0]) ** 2, 0)), np.maximum(1 - (np.maximum(-y, 0) / high[1]) ** 1.65, 0)) * wide
    xs = np.linspace(-1, 1, across)
    P = np.array([[c + side * (x * half(y)) + tall * y - n * bend * (x * half(y)) ** 2 for x in xs] for y in ys])
    vs = (high[0] - ys) / sum(high)

    def frame_uv(u, v):
        y = high[0] - v * sum(high)
        return (u * 2 - 1) * half(y), y

    def front(u, v):
        x, y = frame_uv(u, v)
        edge = np.minimum((1 - np.abs(u * 2 - 1)) * half(y), np.minimum(high[0] - y, (y + high[1]) * 0.45))
        out = lit(rgb("9c2c20"), 1 + 0.12 * noise(101, u, v, 9, 12) + 0.07 * noise(102, u, v, 40, 50))
        arm = 0.52 + 0.9 * np.maximum(np.abs(y) - 6.2, 0) ** 1.3 * 0.35
        bar = 0.52 + 0.9 * np.maximum(np.abs(x) - 2.6, 0) ** 1.3 * 0.4
        cross = np.maximum((np.abs(x) < arm) & (np.abs(y) < 8.9), (np.abs(y - 1.2) < bar) & (np.abs(x) < 4.4))
        rim = np.maximum((np.abs(x) < arm + 0.14) & (np.abs(y) < 9.05), (np.abs(y - 1.2) < bar + 0.14) & (np.abs(x) < 4.55))
        out = np.where(rim[..., None], lit(rgb("5a1a12"), 1), out)
        out = np.where(cross[..., None], lit(rgb("c9983f"), 1.04 + 0.12 * noise(103, u, v, 30, 30)), out)
        out = mix(out, lit(rgb("b98a3e"), 1.0 + 0.12 * noise(104, u, v, 30, 30)), 1 - step(edge, 0.42, 0.5))
        out = mix(out, rgb("4a2a14"), 0.7 * line(edge, 0.52, 0.02, 0.08))
        return mix(out, rgb("e9c57c"), (1 - step(np.abs(v * 26 % 1 - 0.5), 0.16, 0.24)) * line(edge, 0.24, 0.05, 0.06))

    def back(u, v):
        x, y = frame_uv(u, v)
        out = lit(rgb("8d673f"), 0.92 + 0.10 * noise(105, u, v, 26, 4) - 0.35 * line(np.abs(u * 6 % 1 - 0.5), 0.5, 0.02, 0.03))
        strap = np.maximum(line(y - 0.25 * x, 2.6, 0.32, 0.08) * (np.abs(x) < 3.4), line(y - 0.25 * x, -1.2, 0.32, 0.08) * (np.abs(x) < 3.4))
        return mix(out, lit(rgb("5a3520"), 1.1), strap)
    fig.grid("shield", P, bone, front, (12, 24), c - n * 60, vs=vs)
    fig.grid("lining", P - n * 0.32, bone, back, (8, 16), c + n * 60, vs=vs)
    if level < 2:
        o = c + tall * 1.2
        dome = [(1.5, -0.12), (1.45, 0.08), (0.98, 0.16), (0.86, 0.6), (0.5, 0.98), (0, 1.1)]
        dome = dome if level == 0 else dome[::2] + dome[-1:]
        part = fig.lathe("boss", (o, side, tall, n), dome, (14, 8)[level], bone, steel("a2a7ae", 106, (0.2,), rivets=8), 140, size=(6, 3))
        if ((part.p - o) @ n * (part.n @ n)).sum() < 0:
            part.n, part.tris = -part.n, part.tris[:, ::-1]
        # The rim's thickness, so that the board has an edge.
        ring = np.concatenate([P[:, 0], P[::-1, -1]])
        ring = np.r_[ring, ring[:1]]
        fig.grid("rim", np.array([ring + n * 0.04, ring - n * 0.36]), bone, wood("a87c3a", 107), (30, 0.8), c - n * 0.1, 40)


def tagmatic_soldier():
    d, q = unit((0.40, 0.90, -0.12)), np.array([-9.0, -2.2, 35.0])
    n, c = unit((0.42, 0.9, 0)), np.array([8.4, 7.9, 20.4])
    side = np.array([n[1], -n[0], 0])
    left = c - n * 1.55 + Z * 1.9
    SH = 20
    fig = Figure("tagmatic-soldier", SOURCE, 21, {"head": (2, 0, 10)}, {"r": (q, -d, (-4.5, -1.5, -2.0), 0.42), "l": (left, side + Z * 0.25, (2.0, -1.0, -6.0), 0.4)})
    RED, GOLD, TONE = "9e2f22", "c0903c", "8d9299"

    def tunic(u, v):
        out = cloth(RED, 111, 11, 0.13)(u, v)
        for a, b in ((0.60, 0.05), (0.80, 0.10)):
            out = mix(out, lit(rgb(GOLD), 1 + 0.1 * noise(112, u, v, 60, 20)), line(v, a, b, 0.012))
        key = np.abs((u * 34) % 1 - 0.5) + np.abs((v - 0.80) * 7)
        return mix(out, lit(rgb(RED), 0.8), line(key, 0.42, 0.06, 0.05) * line(v, 0.80, 0.08, 0.01))

    def sleeve_paint(u, v):
        out = cloth(RED, 113, 4, 0.14)(u, v)
        return mix(out, lit(rgb(GOLD), 1.02 + 0.12 * np.sin(u * 2 * np.pi * 16)), np.maximum(line(v, 0.93, 0.05, 0.01), line(v, 0.55, 0.035, 0.01)))

    def wrapped(u, v):
        out = leather("5c3a24", 114)(u, v)
        t = (v * 8 + 0.6 * np.sin(2 * np.pi * u)) % 1
        return lit(out, 1 + 0.25 * line(t, 0.4, 0.05, 0.3) - 0.55 * line(t, 0.95, 0.04, 0.08))
    for level in range(3):
        base(fig, level)
        fig.keep(level, lambda lo, hi, b: b == 6 and lo[2] > 31.5 and hi[2] < 38.2, move=fig.lean["Head"], hang=B["Head"])
        hood(fig, level)
        spangen(fig, level, hat_frame(fig, (0.85, 0.05, 36.75), (0.65, 0.76), 4))
        many = (24, 15, 9)[level]
        rows = [(31.2, 2.8, 2.3, 2.4), (30.2, 4.0, 3.0, 3.0), (28.4, 4.55, 3.6, 3.4), (26.4, 4.5, 3.8, 3.4), (24.2, 4.1, 3.55, 3.2), (22.4, 3.9, 3.3, 3.1)]
        rows = rows if level == 0 else [rows[k] for k in ((0, 1, 3, 5) if level == 1 else (0, 2, 5))]
        fig.shell("coat", rows, many, lamellar(TONE, 7, 40, True), None, 95, vs=(31.2 - np.array(rows)[:, 0]) / 8.8)
        belt = [(23.0, 3.95, 3.35, 3.1), (22.9, 4.15, 3.55, 3.3), (22.1, 4.2, 3.6, 3.35), (22.0, 4.0, 3.4, 3.15)]
        fig.shell("belt", belt[1:3] if level else belt, (18, 12, 8)[level], leather("5f3a22", 7, True, 0.5), None, 30)
        legs = {s: Limb(fig, ("pelvis", f"thigh_{s}", f"calf_{s}", f"foot_{s}"), fig.toe[s]) for s in "lr"}
        thigh = table([(-0.05, 1.7), (0.15, 2.2), (0.5, 2.1), (0.85, 1.6), (1.1, 1.45)])
        round_leg = lambda t, a: thigh(t)
        for name, rows, paint, gloss, room, vtop in (
            ("skirt", [(22.4, 3.95, 3.3, 3.1), (20.6, 4.5, 3.85, 3.7), (18.4, 5.1, 4.5, 4.3), (15.8, 5.55, 4.95, 4.75)], lamellar(TONE, 5, 44), 95, 0.9, 22.4),
            ("tunic", [(17.6, 4.6, 4.0, 3.8), (15.6, 5.1, 4.6, 4.4), (14.2, 5.4, 4.9, 4.7), (12.9, 5.6, 5.1, 4.9)], tunic, 0, 0.5, 17.6)):  # fmt: skip
            rows = np.array(rows if level < 2 else [rows[0], rows[3]])
            mid = fig.spine(rows[:, 0])[0]
            fold = 0.0 if name == "skirt" or level else 0.16
            lift = lambda P, mid=mid, room=room: fig.clear(P, mid, [(legs[s], round_leg) for s in "lr"], room)
            wave = lambda P, a, z, mid: P + (fold * np.cos(9 * a)[None] * np.linspace(0, 1, len(P))[:, None])[..., None] * unit((P - mid[:, None]) * [1, 1, 0])
            fig.shell(name, rows, (30 if name == "tunic" else 24, 15, 9)[level], paint, None, gloss, shape=wave, lift=lift, drop=0.6 if name == "skirt" else 1.5, vs=(vtop - rows[:, 0]) / (vtop - rows[-1, 0]))
        for s in "lr":
            leg = legs[s]
            fig.tube(f"hose_{s}", leg, np.linspace(0.05, 1.1, (7, 5, 3)[level]), lambda t, a: round_leg(t, a) * (1 - 0.2 * step(t, 0.9, 0.3)), (11, 8, 5)[level], cloth("7e261c", 115, 4, 0.12))
            boot = table([(0.98, 1.72), (1.02, 1.82), (1.3, 1.7), (1.6, 1.42), (1.9, 1.12), (2.06, 1.1)])
            fig.tube(f"boot_{s}", leg, np.linspace(0.98, 2.06, (9, 6, 4)[level]), lambda t, a: boot(t) * (1 - 0.08 * np.cos(a) * step(t, 1.15, 1.5)), (11, 7, 5)[level], wrapped)
            fig.shoe(s, level, leather("553420", 116), 1.32, (0.7, 0.72), 0.95, 2.8)
            arm = Limb(fig, ("spine_03", f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}"))
            up = table([(0.1, 1.5), (0.5, 1.62), (0.9, 1.5), (1.1, 1.48), (1.5, 1.3), (1.9, 0.98)])
            fig.tube(f"sleeve_{s}", arm, np.linspace(0.1, 1.92, (13, 8, 5)[level]), lambda t, a: up(t) * (1 + (0.03 * np.cos(5 * a + 9 * t) if level == 0 else 0)), (11, 7, 5)[level], sleeve_paint)
            fig.tube(f"wrist_{s}", arm, [1.85, 2.0, 2.2] if level < 2 else [1.85, 2.2], lambda t, a: 0.74 + 0 * t, (8, 6, 4)[level], skin, B[f"hand_{s}"])
            pads(fig, level, arm, s, lamellar(TONE, 4, 14))
            fig.fist(s, level, skin, hand_back)
        o = fig.spine(np.array([22.0]))
        scabbard(fig, level, o[0][0] - o[1][0] * 4.7 + o[2][0] * 1.3 + Z * 0.2, -o[2][0] * 0.55 - Z - o[1][0] * 0.3, 8.6, B["pelvis"], "4d2f1d")
        shaft(fig, level, q, d, 15.0, 19.5, 0.42, wood("7d4f2c", 3, [(0.0, 0.035, "77797c"), (0.95, 1.0, "85898f")]), (6.2, 0.82))
        kite(fig, level, c, n, SH)
        fig.end_level()

    def make(name):
        def row(t, k):
            things = {WEAPON: upright(k["at"], k["to"], d, q)}
            lean, move = np.radians(k["shield_turn"]), k["shield"]
            things[SH] = (lambda m: about(turned(lean), left, left + move)) if name == "strike" else lambda m: between(about(turned(lean), left, left + move), about(turned(np.radians(k["dropped_turn"])), left, k["dropped"]), float(k["let_l"][0]), left)
            hands = {"r": lambda m, w: fig.grip("r", at(w[WEAPON], q), w[WEAPON][:, :3] @ -d, m["spine_03"]), "l": lambda m, w: w[SH]}
            if name == "fall":
                hands = {s: letting(fig, s, hands[s], k) for s in "lr"}
            return fig.pose(k, hands, things, f"{name} {t:.2f}")
        return row

    def walk(m):
        chest = m["spine_03"]
        spear = upright(at(chest, q), unit(d * 0.6 + chest[:, :3] @ d * 0.4), d, q)
        shield = about(turned(np.radians((0, 0, 0))), left, at(chest, left))
        return fig.row(m, {"ahead": 12}, {"r": lambda m, w: fig.grip("r", at(w[WEAPON], q), w[WEAPON][:, :3] @ -d, chest), "l": lambda m, w: w[SH]}, {WEAPON: spear, SH: shield}, "march")

    # Over the shield's edge: he draws back, steps in behind the shield, and the whole right side comes over with the spear.
    strike = {
        "at": {0: q, 0.19: (-9.8, -8.2, 38.2), 0.35: (-3.0, 12.2, 32.2), 0.51: (-2.8, 12.4, 30.6), 0.71: (-7.6, 1.0, 34.6), 0.87: (-9.0, -2.6, 35.2), 1: q},
        "to": {0: d, 0.19: (0.24, 1, 0.22), 0.35: (0.12, 1, -0.12), 0.51: (0.12, 1, -0.20), 0.73: (0.3, 1, -0.05), 0.88: d, 1: d},
        "shift": {0: (0, 0, 0), 0.17: (-0.8, -2.2, -0.8), 0.34: (0.4, 2.8, -1.7), 0.51: (0.4, 3.2, -2.0), 0.74: (0, -0.3, -0.3), 1: (0, 0, 0)},
        "hips": {0: (0, 0, 0), 0.16: (0, 0, 16), 0.33: (-5, 0, -22), 0.50: (-5, 0, -23), 0.74: (0, 0, 3), 1: (0, 0, 0)},
        "waist": {0: (0, 0, 0), 0.19: (12, 0, 22), 0.35: (-22, 0, -34), 0.51: (-24, 0, -35), 0.74: (0, 0, 5), 1: (0, 0, 0)},
        "head": {0: (0, 0, 0), 0.20: (-6, 0, -26), 0.35: (18, 0, 36), 0.51: (21, 0, 36), 0.74: (0, 0, -6), 1: (0, 0, 0)},
        "shield": {0: (0, 0, 0), 0.20: (-1.8, 0.6, 1.2), 0.35: (0.2, -0.6, 0.0), 0.51: (0.3, -0.8, -0.1), 0.74: (-0.6, 0.2, 0.6), 1: (0, 0, 0)},
        "shield_turn": {0: (0, 0, 0), 0.20: (-4, 0, 14), 0.35: (5, 0, -14), 0.51: (5, 0, -15), 0.74: (0, 0, 4), 1: (0, 0, 0)},
        "foot_l": {0: (0, 0, 0), 0.12: (0, 0, 0), 0.24: (0, 1.2, 1.4), 0.33: (-0.2, 2.4, 0), 0.60: (-0.2, 2.4, 0), 0.71: (0, 1.0, 0.8), 0.82: (0, 0, 0), 1: (0, 0, 0)},
        "heel_r": {0: 0, 0.2: 0, 0.34: 36, 0.51: 36, 0.69: 0, 1: 0},
    }  # fmt: skip
    down = collapse(fig, q, d, 0) | {
        "at": {0: q, 0.15: q + [-0.4, -0.6, 0.4], 0.45: (-13.0, -6.0, 20.0), 0.74: (-15.0, -8.0, 0.5), 1: (-15.0, -8.0, 0.5)},
        "to": {0: d, 0.15: (0.3, 0.9, 0.2), 0.45: (0.1, 1, 0.3), 0.74: (0.12, 1, 0), 1: (0.12, 1, 0)},
        "to_r": {0: q, 0.45: (-10.0, -1.0, 29), 0.75: (-9.5, -1.0, 28), 1: (-9.5, -1.0, 28)},
        "shield": {0: (0, 0, 0), 0.2: (0.6, -1, 0.8), 1: (0.6, -1, 0.8)}, "shield_turn": {0: (0, 0, 0), 0.2: (8, 0, 0), 1: (8, 0, 0)},
        "dropped": {0: left, 0.2: left + [0.6, -1, 0.8], 0.72: (16.5, 3.0, 2.2), 1: (16.5, 3.0, 2.2)}, "dropped_turn": {0: (0, 0, 0), 0.2: (8, 0, 0), 0.72: (84, 0, 10), 1: (84, 0, 10)},
        # His feet slide out from under him, or his thighs come up through the skirt of his armour.
        "foot_r": {0: (0, 0, 0), 0.2: (0, 0, 0), 0.72: (-1.2, 10, 0), 1: (-1.2, 10, 0)},
        "foot_l": {0: (0, 0, 0), 0.2: (0, 0, 0), 0.72: (1.6, 4.5, 0.3), 1: (1.6, 4.5, 0.3)}, "tilt_l": {0: (0, 0, 0), 0.2: (0, 0, 0), 0.72: (36, 0, 0), 1: (36, 0, 0)},
    }  # fmt: skip
    return finish(fig, fig.march(walk), fig.clip(STRIKE, strike, make("strike")), fig.clip(FALL, down, make("fall"), steady=True), [WEAPON, SH], 18.5)


def pads(fig, level, arm, s, paint):
    """A laced guard over the shoulder and upper arm."""
    ts = np.array((-0.4, -0.33, -0.12, 0.1, 0.35, 0.6, 0.72) if level == 0 else (-0.4, -0.15, 0.25, 0.72) if level == 1 else (-0.4, 0.05, 0.72))
    r = table([(-0.4, 0.02), (-0.33, 1.2), (-0.12, 1.9), (0.1, 2.1), (0.72, 2.15)])
    P, mid = arm.ring(ts, lambda t, a: r(t), (12, 8, 5)[level])
    shares = fig.shares_at(arm, 0.5)[None] * step(ts, -0.2, 0.5)[:, None] * 0.9
    shares[:, B["spine_03"]] = 0
    shares[:, B["spine_03"]] = 1 - shares.sum(1)
    fig.grid(f"guard_{s}", P, shares[:, None].repeat(P.shape[1], 1), paint, (11, 6), mid[:, None], 95, vs=(ts + 0.4) / 1.12)


# --- Crossbowman ---------------------------------------------------------------------------

STRING, BOLT, PAVISE = 20, 21, 22


def quilted(colour, many, rows=0, seed=1):
    """A padded coat, sewn in upright channels."""
    def paint(u, v):
        x = np.abs(u * many % 1 - 0.5) * 2
        out = lit(rgb(colour), 0.86 + 0.2 * step(1 - x, 0, 0.55) + 0.08 * noise(seed, u, v, 21, 8) - 0.42 * line(x, 1, 0.02, 0.10))
        stitch = line(x, 1, 0.03, 0.05) * (v * 46 % 1 > 0.45)
        out = mix(out, rgb("8f7a55"), 0.6 * stitch)
        if rows:
            out = lit(out, 1 - 0.16 * line(np.abs(v * rows % 1 - 0.5), 0.5, 0.02, 0.10))
        return out
    return paint


def frame_of(f, top):
    f = unit(f)
    top = perp(np.asarray(top, float), f)
    return np.stack([f, top, np.cross(f, top)], 1)


def crossbow(fig, level, q, f, top):
    """Tiller, stirrup, steel-grey bow of horn and sinew, long trigger and string. It lies spanned in the pack. The string's middle hangs on
    a bone of its own, and the tips of the bow follow it a quarter of the way."""
    side, n = np.cross(f, top), (8, 6, 4)[level]
    spot = lambda a, b=0.0, c=0.0: q + f * a + top * b + side * c
    ts = [(-1.7, 0.42, 0.62), (-1.6, 0.5, 0.75), (0, 0.5, 0.72), (6.5, 0.55, 0.78), (8.5, 0.62, 0.86), (12, 0.56, 0.78), (16.6, 0.55, 0.72), (17.1, 0.45, 0.55)]
    ts = ts if level == 0 else ts[1::2]

    def tiller(u, v):
        out = wood("8a5a32", 121)(u, v)
        up = line(u, 0.75, 0.03, 0.02) * (v > 0.58)
        out = mix(out, lit(rgb("e2d3ae"), 1.0), up)
        out = mix(out, rgb("d9c79c"), line(v, 0.555, 0.02, 0.004))
        return mix(out, lit(rgb("8b6a3c"), 0.9 + 0.3 * np.sin(v * 520)), line(v, 0.945, 0.03, 0.004))
    fig.rod("tiller", [spot(t) for t, *_ in ts], [w for _, *w in ts], n, WEAPON, tiller, up=top, size=(3.4, 16))
    many = (13, 9, 5)[level]
    x = np.linspace(-1, 1, many)
    back = 15.6 - 3.7 * np.abs(x) ** 1.9
    line_ = np.array([spot(b, 0.35, 8.0 * t) for t, b in zip(x, back)])
    fat = np.stack([0.30 + 0.0 * x, 0.52 - 0.24 * np.abs(x)], 1) * (1, 1.1, 1.3)[level]
    hang = np.zeros((many, fig.bones))
    hang[:, STRING] = 0.27 * np.abs(x) ** 2
    hang[:, WEAPON] = 1 - hang[:, STRING]

    def prod(u, v):
        out = lit(rgb("6f6a62"), 1 + 0.14 * noise(122, u, v, 6, 40))
        out = mix(out, lit(rgb("b9ab8c"), 1), 0.75 * line(np.abs(v - 0.5), 0.47, 0.02, 0.005))
        for w in (0.2, 0.32, 0.68, 0.8):
            out = mix(out, rgb("c8b48a"), 0.7 * line(v, w, 0.008, 0.003))
        return mix(out, lit(rgb("9a7a4a"), 0.9 + 0.2 * np.sin(v * 700)), line(v, 0.5, 0.045, 0.004))
    fig.rod("prod", line_, fat, (7, 5, 4)[level], hang[:, None].repeat((7, 5, 4)[level] + 1, 1), prod, 40, up=top, size=(2.2, 12))
    nut = spot(8.0, 0.95)
    r = (0.10, 0.13, 0.17)[level]
    cord = np.array([line_[0] + top * 0.1, nut - side * 0.55, nut, nut + side * 0.55, line_[-1] + top * 0.1])
    pull = np.zeros((5, fig.bones))
    pull[[0, 4]], pull[1:4, STRING] = hang[0], 1
    fig.rod("string", cord, [r] * 5, (5, 4, 3)[level], pull[:, None].repeat((5, 4, 3)[level] + 1, 1), wood("d9caa0", 123), up=top, size=(0.8, 6))
    if level < 2:
        loop = [spot(a, 0, c) for a, c in ((16.6, -0.75), (17.6, -1.05), (19.0, -1.15), (19.72, -0.8), (19.8, 0), (19.72, 0.8), (19.0, 1.15), (17.6, 1.05), (16.6, 0.75))]
        fig.rod("stirrup", loop if level == 0 else loop[::2], [0.2] * (9 if level == 0 else 5), (5, 4)[level], WEAPON, steel("7e838a", 124), 110, up=top, size=(1, 8))
        fig.rod("trigger", [spot(7.4, -0.7), spot(6.6, -1.5), spot(3.5, -1.75), spot(0.6, -1.9)], [0.13, 0.16, 0.15, 0.1], (5, 4)[level], WEAPON, steel("7e838a", 125), 110, up=top, size=(1, 7))
        fig.rod("nut", [nut - side * 0.5 - top * 0.25, nut + side * 0.5 - top * 0.25], [0.42, 0.42], (8, 5)[level], WEAPON, wood("dccba0", 126), up=top, size=(2, 1))
    return nut


def bolt(fig, level, tail, way, bone, up, name="bolt"):
    """A stout bolt with a square head and two vanes."""
    way = unit(way)
    fig.rod(name, [tail + way * t for t in (0, 0.1, 5.2, 5.25, 5.7, 6.6)][:: 1 if level < 2 else 2], [0.1, 0.17, 0.19, 0.29, 0.3, 0.02][:: 1 if level < 2 else 2], (5, 4, 3)[level], bone,
            lambda u, v: np.where((v > 0.79)[..., None], lit(rgb("8a9098"), 1.05), lit(rgb("b98a55"), 1 + 0.1 * noise(131, u, v, 5, 20))), size=(1, 6))  # fmt: skip
    if level < 2:
        side = unit(np.cross(way, up))
        for k, s in enumerate((-1, 1)):
            P = np.array([[tail + way * a + side * s * b for a in (0.25, 1.0, 1.9)] for b in (0.1, 0.62)])
            P[1, 0] -= way * 0.2
            P[1, 2] = P[0, 2]
            fig.grid("vane", P, bone, lambda u, v: lit(rgb("cdbf9f"), 1 + 0.2 * np.sin(u * 40)), (1.8, 0.8), tail - unit(up) * 50, double=True)


def pavise(fig, level, foot, wide, high):
    """A standing shield of boards under painted linen, with the hollow keel down its middle that takes the prop."""
    many, rows = (11, 7, 5)[level], (4, 3, 2)[level]
    x = np.array({0: [-1, -0.93, -0.6, -0.4, -0.2, 0, 0.2, 0.4, 0.6, 0.93, 1], 1: [-1, -0.6, -0.25, 0, 0.25, 0.6, 1], 2: [-1, -0.27, 0, 0.27, 1]}[level])
    keel = 0.95 * (1 - step(np.abs(x), 0.05, 0.42))
    top = high - 0.9 * np.maximum(np.abs(x) - 0.62, 0) ** 1.5 * 3
    P = np.array([[foot + X * a * wide + Y * (k - 0.35 * a * a) + Z * (t * v) for a, k, t in zip(x, keel, top)] for v in np.linspace(1, 0, rows)])

    def front(u, v):
        a, h = u * 2 - 1, (1 - v) * high
        out = lit(rgb("a52f20"), 1 + 0.10 * noise(141, u, v, 7, 14) + 0.07 * noise(142, u, v, 50, 70))
        stripe = line(v * high - 0.95 * (a + 1) * wide - 6.2, 0, 2.5, 0.08)
        edge2 = line(np.abs(v * high - 0.95 * (a + 1) * wide - 6.2), 2.62, 0.08, 0.06)
        out = mix(out, lit(rgb("d3a13a"), 1 + 0.08 * noise(143, u, v, 40, 60)), stripe)
        out = mix(out, rgb("5b1c12"), 0.6 * edge2)
        worn = step(noise(144, u, v, 38, 60) + 0.7 * step(np.maximum(np.abs(a), np.abs(v * 2 - 1)), 0.75, 1), 0.98, 1.12)
        out = mix(out, lit(rgb("c9ae80"), 0.95), 0.75 * worn)
        out = lit(out, 1 + 0.3 * line(a, -0.06, 0.05, 0.12) - 0.35 * line(np.abs(a), 0.31, 0.02, 0.07))
        rim = np.minimum((1 - np.abs(a)) * wide, np.minimum(h, v * high))
        out = mix(out, leather("6b4427", 145)(u, v), 1 - step(rim, 0.42, 0.5))
        out = mix(out, rgb("3a2212"), 0.6 * line(rim, 0.52, 0.02, 0.1))
        nail = np.minimum(np.hypot(((1 - np.abs(a)) * wide - 0.24) * 4, (v * 13 % 1 - 0.5) * 9), np.hypot((np.minimum(h, v * high) - 0.24) * 4, (u * 5 % 1 - 0.5) * 9))
        return mix(out, rgb("b9b4a6"), 1 - step(nail, 0.5, 0.8))

    def back(u, v):
        a = u * 2 - 1
        out = lit(rgb("8b6238"), 0.92 + 0.10 * noise(146, u, v, 30, 3) - 0.4 * line(np.abs(u * 7 % 1 - 0.5), 0.5, 0.015, 0.02))
        out = lit(out, 1 - 0.35 * line(a, 0, 0.16, 0.14))
        for q in (0.2, 0.74):
            out = mix(out, lit(rgb("73502d"), 1 + 0.1 * noise(147, u, v, 60, 9)), line(v, q, 0.035, 0.004))
        return out
    vs = np.linspace(0, 1, rows)
    fig.grid("pavise", P, PAVISE, front, (wide * 2.2, high), foot - Y * 60 + Z * high / 2, us=(x + 1) / 2, vs=vs)
    fig.grid("boards", P - Y * 0.5, PAVISE, back, (wide * 1.4, high * 0.6), foot + Y * 60 + Z * high / 2, us=(x + 1) / 2, vs=vs)
    ring = np.concatenate([P[::-1, 0], P[0, 1:], P[1:, -1], P[-1, -2::-1]])
    fig.grid("edge", np.array([ring, ring - Y * 0.5]), PAVISE, leather("5f3c22", 148), (40, 0.7), foot + Z * high / 2)


def crossbowman():
    down, front = np.array([0.02, 0.055, -1.0]), Y
    f = unit(down)
    top = perp(front, f)
    q = np.array([-10.3, 1.75, STONE + 0.03 + 19.95])
    foot, wide, high = np.array([5.9, 2.5, STONE + 0.05]), 4.7, 26.6
    left = foot + [-1.4, -0.28, high - 0.25]
    fig = Figure("crossbowman", SOURCE, 23, {"head": (2, 0, 0)}, {"r": (q, f, (-2.5, -1.5, -6.0), 0.62), "l": (left, -X, (1.0, -4.0, -3.5), 0.42)})
    LINEN, HOSE, TONE = "d3bf97", "6c6238", "a0a6ae"
    # A case of bolts at his left hip, their feathers up; the one he will shoot stands a little out of it.
    hip, along, out_ = fig.spine(np.array([20.5]))
    case_top = hip[0] + out_[0] * 3.9 + along[0] * 2.0 + Z * 0.3
    slope = unit((0.18, 0.12, -1.0))
    ready = case_top - slope * 2.6 + out_[0] * 0.05
    hung = hip[0] + out_[0] * 3.45 - along[0] * 0.6 + Z * 3.4  # A strap from his belt, and the claw at its end.
    hook = hung + out_[0] * 1.3 - Z * 5.3
    catch = hook - Z * 2.27 + out_[0] * 0.45  # Where the string lies in the claw.
    nut = None
    for level in range(3):
        base(fig, level)
        fig.keep(level, lambda lo, hi, b: b == 6 and hi[2] < 41.5, move=fig.lean["Head"], hang=B["Head"])
        chest = fig.lean["spine_03"]
        fig.keep(level, lambda lo, hi, b: b == B["spine_03"] and lo[2] > 28.0 and hi[0] - lo[0] > 7, move=chest, hang=B["spine_03"])
        kettle(fig, level, hat_frame(fig, (-3.35, -0.75, 39.75), (0, 1), 9), 2.65, 3.1, 1.05, TONE)
        many = (26, 16, 9)[level]
        rows = [(32.6, 2.8, 2.1, 2.2), (31.4, 3.9, 2.8, 2.9), (29.6, 4.25, 3.3, 3.2), (27.4, 4.2, 3.45, 3.2), (25.2, 3.9, 3.3, 3.0), (23.4, 3.7, 3.1, 2.95)]
        rows = rows if level == 0 else [rows[k] for k in ((0, 1, 3, 5) if level == 1 else (0, 2, 5))]
        fig.shell("coat", rows, many, quilted(LINEN, 26, 0, 151), None, vs=(32.6 - np.array(rows)[:, 0]) / 9.2)
        legs = {s: Limb(fig, ("pelvis", f"thigh_{s}", f"calf_{s}", f"foot_{s}"), fig.toe[s]) for s in "lr"}
        thigh = table([(-0.05, 1.7), (0.15, 2.05), (0.5, 1.95), (0.85, 1.5), (1.0, 1.42), (1.25, 1.52), (1.5, 1.4), (1.8, 1.0), (2.06, 0.95)])
        round_leg = lambda t, a: thigh(t) * (1 - 0.09 * np.cos(a) * step(t, 1.15, 1.5))
        rows = np.array([(23.8, 3.72, 3.12, 2.97), (21.6, 4.05, 3.4, 3.4), (18.8, 4.5, 3.75, 3.75), (15.6, 4.85, 4.05, 4.0)])
        rows = rows if level < 2 else rows[[0, 3]]
        mid = fig.spine(rows[:, 0])[0]
        lift = lambda P: fig.clear(P, mid, [(legs[s], round_leg) for s in "lr"], 0.5)

        def flare(u, v):
            out = quilted(LINEN, 26, 0, 152)(u, v)
            out = mix(out, lit(rgb("5d4a30"), 0.7), line(u, 0.5, 0.004, 0.006) * step(v, 0.32, 0.4))
            return mix(out, lit(rgb(LINEN), 0.75), line(v, 0.965, 0.012, 0.012))
        fig.shell("skirt", rows, many, flare, None, lift=lift, drop=2.8, vs=(23.8 - rows[:, 0]) / 8.2)
        belt = [(24.3, 3.78, 3.2, 3.05), (24.2, 4.0, 3.42, 3.27), (23.3, 4.05, 3.47, 3.32), (23.2, 3.85, 3.27, 3.12)]
        fig.shell("belt", belt[1:3] if level else belt, (18, 12, 8)[level], leather("6a4226", 7, True, 0.42), None, 30)
        if level == 0:  # The claw that spans the bow.
            fig.rod("strap", [hung, hung + out_[0] * 0.35 - Z * 1.0, hook + Z * 1.6, hook - Z * 0.1], [(0.42, 0.09)] * 4, 4, B["pelvis"], leather("5f3a22", 160, True), up=out_[0], size=(1.6, 6))
            for x in (-0.28, 0.28):
                fig.rod("claw", [hook + along[0] * x, hook + along[0] * x - Z * 2.0 + out_[0] * 0.1, hook + along[0] * x - Z * 2.5 + out_[0] * 0.45, hook + along[0] * x - Z * 2.1 + out_[0] * 0.8], [0.14, 0.14, 0.13, 0.07], (5, 4)[level], B["pelvis"], steel("8a8f96", 153), 110, size=(1, 3))
        fig.rod("case", [case_top, case_top + slope * 0.1, case_top + slope * 5.4, case_top + slope * 5.5], [(0.75, 0.55), (0.98, 0.72), (0.72, 0.52), (0.1, 0.1)], (8, 6, 4)[level], B["pelvis"], leather("6e4729", 154, True), up=out_[0], size=(5, 6))
        for k, (a, b) in enumerate(((-0.5, 0.1), (0.5, -0.05), (0.1, -0.3)) if level == 0 else ()):
            at_ = case_top + along[0] * a + out_[0] * b - slope * (1.7 + 0.2 * k)
            fig.rod("quill", [at_, at_ + slope * 2.4], [(0.34, 0.09), (0.12, 0.1)], 4, B["pelvis"], wood("cbbd9d", 155), size=(1, 2), up=out_[0] + along[0] * (k - 1) * 0.6)
        for s in "lr":
            fig.tube(f"hose_{s}", legs[s], np.linspace(0.02, 2.06, (15, 9, 5)[level]), lambda t, a: round_leg(t, a) * (0.7 + 0.3 * step(t, 0.25, 0.6)), (11, 7, 5)[level], cloth(HOSE, 156, 4, 0.12))
            fig.shoe(s, level, leather("6b4025", 157), 1.3, (0.62, 0.68), 0.95, 2.9)
            arm = Limb(fig, ("spine_03", f"upperarm_{s}", f"lowerarm_{s}", f"hand_{s}"))
            up = table([(-0.36, 0.02), (-0.3, 0.9), (-0.1, 1.6), (0.25, 1.85), (0.6, 1.75), (0.95, 1.55), (1.3, 1.5), (1.65, 1.2), (1.85, 1.02)])
            ts = [-0.36, -0.3, -0.1, 0.12, 0.35, 0.55, 0.72, 0.84, 0.95, 1.05, 1.16, 1.3, 1.5, 1.7, 1.85]
            ts = ts if level == 0 else ts[::2] if level == 1 else [-0.36, 0.0, 0.6, 1.1, 1.85]
            fig.tube(f"sleeve_{s}", arm, ts, lambda t, a: up(t) * (1 + (0.03 * np.cos(11 * a) if level == 0 else 0)), (12, 8, 5)[level], quilted(LINEN, 11, 0, 158))
            cuff = table([(1.55, 1.2), (1.6, 1.38), (1.8, 1.16), (1.92, 1.02)])
            fig.tube(f"cuff_{s}", arm, [1.55, 1.6, 1.8, 1.92] if level < 2 else [1.58, 1.92], lambda t, a: cuff(t), (11, 7, 5)[level], leather("6a4226", 159, True), None)
            fig.tube(f"wrist_{s}", arm, [1.82, 2.0, 2.2], lambda t, a: 0.74 + 0 * t, (8, 6, 4)[level], skin, B[f"hand_{s}"])
            fig.fist(s, level, skin, hand_back)
        nut = crossbow(fig, level, q, f, top)
        bolt(fig, level, ready, slope, BOLT, out_[0])
        pavise(fig, level, foot, wide, high)
        fig.end_level()

    rest = frame_of(f, top)
    side = np.cross(f, top)

    def bow(k):
        return about(frame_of(k["muzzle"], k["groove"]) @ rest.T, q, np.asarray(k["at"], float))

    def laid(w):  # The bolt in the groove, its tail at the nut.
        m = w[WEAPON]
        b = frame_of(f, top) @ frame_of(slope, out_[0]).T
        return after(m, about(b, ready, nut + top * 0.12 + f * 0.25))

    # Each place his hands go to, for one moment's trunk and things.
    spots = {
        "butt": lambda s, m, w: fig.grip(s, at(w[WEAPON], q), w[WEAPON][:, :3] @ f, m["spine_03"]),
        "stock": lambda s, m, w: fig.grip(s, at(w[WEAPON], q + f * 5.6 - top * 0.15), w[WEAPON][:, :3] @ f, m["spine_03"]),
        "tiller": lambda s, m, w: fig.grip(s, at(w[WEAPON], q + f * 2.7 - top * 0.15), w[WEAPON][:, :3] @ f, m["spine_03"]),
        "groove": lambda s, m, w: fig.grip(s, at(w[WEAPON], nut + top * 0.7 + f * 0.6), w[WEAPON][:, :3] @ f, m["spine_03"]),
        "case": lambda s, m, w: fig.grip(s, at(m["pelvis"], ready + slope * 0.4), m["pelvis"][:, :3] @ slope, m["spine_03"]),
        "pavise": lambda s, m, w: w[PAVISE],
    }  # fmt: skip
    SLACK = 5.6

    def shot(share):
        return np.c_[np.eye(3), f * SLACK * share]

    def hand(s, stops, t):
        """Where a hand is at t on its way from one place to the next."""
        times = [x for x, _ in stops]
        i = min(max(np.searchsorted(times, t, "right") - 1, 0), len(stops) - 2)
        u = float(step(t, times[i], times[i + 1]))
        one, two = spots[stops[i][1]], spots[stops[i + 1][1]]
        return lambda m, w: one(s, m, w) if stops[i][1] == stops[i + 1][1] or u == 0 else two(s, m, w) if u == 1 else between(one(s, m, w), two(s, m, w), u, fig.hold[s][0])

    # He sets a bolt, aims and shoots (0.35). Then the stirrup goes to the ground and his foot into it, he squats, the claw at his belt
    # takes the string, and he stands up with it, both hands on the stock.
    LOOSE, HOOKED, NOCKED = 0.35, 0.60, 0.74
    lefts = [(0, "pavise"), (0.09, "case"), (0.115, "case"), (0.205, "groove"), (0.21, "groove"), (0.235, "stock"), (0.39, "stock"), (0.54, "tiller"), (0.70, "tiller"), (0.93, "pavise"), (1, "pavise")]
    rights = [(0, "butt"), (1, "butt")]

    def draw(t):
        return 1.0 if t < LOOSE or t > NOCKED else 0.0 if t < HOOKED else float(np.interp(t, *drawn))

    def act(t, k):
        w, slack = {WEAPON: bow(k)}, 1 - draw(t)
        gone = 0.0 if LOOSE < t < 0.97 else 1.0

        def shaft_at(m):
            lie = laid(w)
            if t <= 0.10 or t > 0.85:
                place = m["pelvis"]
            elif t >= 0.21:  # The string pushes it on, and it is gone at its point: the map draws its flight. Unseen, it goes back to the case.
                place = lie if t < LOOSE else after(about(np.eye(3), q, q + w[WEAPON][:, :3] @ f * SLACK), lie)
            else:
                place = between(m["pelvis"], lie, float(step(t, 0.10, 0.21)), ready + slope * 2)
            size, point = max(gone, 1e-3), ready + slope * 6.6
            return np.c_[place[:, :3] * size, at(place, point) - place[:, :3] @ point * size]
        things = {WEAPON: w[WEAPON], STRING: after(w[WEAPON], shot(slack)), BOLT: shaft_at, PAVISE: np.eye(3, 4)}
        hands = {"l": hand("l", lefts, t), "r": hand("r", rights, t)}
        return fig.pose(k, hands, things, f"strike {t:.2f}")

    floor = STONE + 0.03 + 19.95
    planted = catch * [1, 0, 0] + [-1.10, -2.38, STONE + 0.5]  # The stirrup's end. The tiller leans away from his chest.
    along_nut, over = (nut - q) @ f, (nut - q) @ top
    longest = 19.8 - along_nut
    knee_r, knee_l, back_l = (-7, 1.8, 0), (5, 1.4, 0), (1.35, -1.75, 0)  # His knees go out past the bow.
    # He squats with his back straight and lifts with his legs. For each end of the draw: hips, waist, and how far ahead.
    LOW, HIGH = (-31.2, -38, 0.0), (-20.2, -20, -2.0)

    def squat(hips, waist, ahead, reach):
        """Where his hips are when the string in the claw lies `reach` above the stirrup's end."""
        v = at(fig.trunk({"shift": (0, ahead, 0), "hips": (hips, 0, 0)}, fig.K)["pelvis"], catch) - planted
        return 0, ahead, float(np.sqrt(reach**2 + over**2 - v[0] ** 2 - v[1] ** 2) - v[2])
    in_stirrup = (planted[0] + 5.85, planted[1] - 0.5, 0.65)
    low, high = squat(*LOW, longest - SLACK), squat(*HIGH, longest)
    # Up to his shoulder, and down in front of him: the ways the stock goes clear of his hood.
    raised, lifted, laying = np.array([(-6.6, 5.3, 26.5), (-8.4, 3.5, 31), (-9, -2.8, 35.87)])
    aim, down_, out = np.array([(-6.9, 1.8, 34.2), (-7.6, 3.0, 33.9), (-6, 10, 27.2)])
    points = [(-0.35, 0.92, -0.53), (-0.18, 1.85, -0.06)]
    swing = {0.11: raised, 0.155: lifted, 0.20: laying, 0.27: aim, 0.35: aim, 0.37: aim + [-0.1, -0.8, 0.4], 0.42: down_, 0.48: out, 0.52: (-3.9, 12.1, 18.4)}
    leave = (-5.8, 3.6, 1.9)
    strike = {
        "at": {0: q, **swing, 0.88: (-10.9, 3.9, 23.9), 0.93: (-9.8, 4.6, floor + 1.2), 1: q},
        "muzzle": {0: f, 0.11: points[0], 0.155: points[1], 0.20: (0.02, 1, -0.10), 0.28: (0, 1, 0), 0.35: (0, 1, 0), 0.37: (0, 1, 0.05), 0.42: (0, 1, -0.05), 0.48: (-0.29, 0.14, -0.46), 0.52: (-0.23, -0.26, -0.38), 0.88: (0.01, 0.26, -0.74), 1: f},
        "groove": {0: top, 0.11: (0, 0.7, 0.7), 0.22: (0, 0, 1), 0.42: (0, 0, 1), 0.48: (-1.33, -0.62, -0.41), 0.88: (-1.73, 0.02, 0.1), 0.93: (-0.7, 0.8, 0), 1: top},
        "shift": {0: (0, 0, 0), 0.25: (0.2, -0.6, -0.4), 0.35: (0.2, -0.5, -0.4), 0.38: (0.1, -1.0, -0.5), 0.54: np.add(low, (0, 0, 0.5)), 0.585: low, 0.60: low, NOCKED: high, 0.79: np.subtract(high, (0, 1.6, 0.5)), 0.88: (0, -0.3, -0.4), 1: (0, 0, 0)},
        "hips": {0: (0, 0, 0), 0.25: (0, 0, 14), 0.38: (2, 0, 15), 0.55: (LOW[0], 0, 0), 0.60: (LOW[0], 0, 0), NOCKED: (HIGH[0], 0, 0), 0.79: (HIGH[0], 0, 0), 0.89: (0, 0, 0), 1: (0, 0, 0)},
        "waist": {0: (0, 0, 0), 0.25: (-3, 0, 12), 0.35: (-3, 0, 12), 0.38: (2, 0, 12), 0.55: (LOW[1], 0, 0), 0.60: (LOW[1], 0, 0), NOCKED: (HIGH[1], 0, 0), 0.79: (HIGH[1], 0, 0), 0.89: (-3, 0, 0), 1: (0, 0, 0)},
        "head": {0: (0, 0, 0), 0.10: (-14, 0, -4), 0.25: (-4, -9, -26), 0.35: (-4, -9, -26), 0.54: (12, 0, 0), 0.60: (14, 0, 0), 0.78: (4, 0, 0), 1: (0, 0, 0)},
        "foot_r": {0: (0, 0, 0), 0.42: (0, 0, 0), 0.50: (in_stirrup[0] / 2, in_stirrup[1] / 2, 1.7), 0.56: in_stirrup, 0.79: in_stirrup, 0.85: (in_stirrup[0] / 2, in_stirrup[1] / 2, 1.2), 0.91: (0, 0, 0), 1: (0, 0, 0)},
        "foot_l": {0: (0, 0, 0), 0.38: (0, 0, 0), 0.43: (1.1, -2.0, 1.1), 0.48: back_l, 0.83: back_l, 0.89: (1.1, -2.0, 1.1), 0.95: (0, 0, 0), 1: (0, 0, 0)},
        "tilt_r": {0: (0, 0, 0), 0.42: (0, 0, 0), 0.55: (0, 0, -24), 0.78: (0, 0, -24), 0.91: (0, 0, 0), 1: (0, 0, 0)},
        "elbow_r": {0: (0, 0, 0), 0.27: (-4, 0, 2), 0.38: (-4, 0, 2), 0.54: (-3, -3, 0), 0.76: (-3, -3, 0), 1: (0, 0, 0)},
        "elbow_l": {0: (0, 0, 0), 0.1: (2, 0, -4), 0.27: (1, 0, -8), 0.38: (1, 0, -8), 0.54: (3, -3, 0), 0.76: (3, -3, 0), 1: (0, 0, 0)},
        "knee_r": {0: (0, 0, 0), 0.40: (0, 0, 0), 0.55: knee_r, 0.79: knee_r, 0.92: (0, 0, 0), 1: (0, 0, 0)},
        "knee_l": {0: (0, 0, 0), 0.40: (0, 0, 0), 0.55: knee_l, 0.79: knee_l, 0.92: (0, 0, 0), 1: (0, 0, 0)},
        "heel_l": {0: 0, 0.48: 0, 0.56: 10, 0.62: 10, 0.74: 0, 1: 0},
    }  # fmt: skip

    # While he spans, the tiller leans so that the string lies in the claw, and the claw carries it up to the nut as he stands up.
    times = np.arange(33, 48) / (STRIKE - 1)
    tracks = {n: pchip(list(strike[n]), np.array(list(strike[n].values()), float), times) for n in ("shift", "hips")}
    pulled = []
    for i, t in enumerate(times):
        v = at(fig.trunk({n: x[i] for n, x in tracks.items()}, fig.K)["pelvis"], catch) - planted
        reach = np.sqrt(v @ v - over**2)
        up = (reach * v + over * np.linalg.norm(v) * perp(Y + X * 0.07, unit(v))) / (v @ v)  # From the stirrup to the butt.
        strike["at"][t], strike["muzzle"][t], strike["groove"][t] = planted + up * 19.8, -up, v - reach * up
        pulled.append((reach - longest) / SLACK + 1)
    drawn = times, np.clip(pulled, 0, 1)
    strike["at"][0.83] = strike["at"][times[-1]] + leave  # Off the hook, and clear of his legs.
    strike["muzzle"][0.83], strike["groove"][0.83] = (0.08, 0.02, -1.01), (-0.43, 1.04, -0.27)
    lost = max(abs(p - draw(t)) * SLACK for t, p in zip(times, pulled) if HOOKED - 0.02 < t <= NOCKED)  # From the row before he pulls.
    if lost > 0.1:
        raise SystemExit(f"the string leaves the claw by {lost:.2f}: " + " ".join(f"{p:.2f}" for p in pulled))
    for n in ("at", "muzzle", "groove"):
        strike[n] = dict(sorted(strike[n].items()))

    def drop(t, k):
        lean = turned(np.radians(k["pavise_turn"]))
        low = np.array([foot[0], foot[1], STONE])
        things = {WEAPON: bow(k), PAVISE: about(lean, low, low + k["pavise"])}
        things |= {STRING: things[WEAPON], BOLT: lambda m: m["pelvis"]}
        hands = {"r": lambda m, w: spots["butt"]("r", m, w), "l": lambda m, w: w[PAVISE]}
        return fig.pose(k, {s: letting(fig, s, hands[s], k) for s in "lr"}, things, f"fall {t:.2f}")

    down_ = collapse(fig, q, f, 0) | {
        # The bow is on the ground before his foot slides out over it.
        "at": {0: q, 0.15: (-9.8, 0.6, 23.3), 0.3: (-12.4, 1.2, 18.9), 0.45: (-14.2, -6.6, 5.8), 0.6: (-14.2, -7.4, 2.4), 0.72: (-14.9, -8.4, 1.6), 1: (-14.9, -8.4, 1.6)},
        "muzzle": {0: f, 0.15: (0.0, 0.2, -1), 0.3: (0, 0.51, -0.82), 0.45: (0.08, 1, -0.3), 0.6: (0.15, 1, -0.05), 0.72: (0.15, 1, 0), 1: (0.15, 1, 0)},
        "groove": {0: top, 0.15: (0, 1, 0.2), 0.3: (0.03, 0.8, 0.53), 0.45: (0, 0.25, 1), 0.72: (0, 0, 1), 1: (0, 0, 1)},
        "to_r": {0: q, 0.45: (-12.5, 2.0, 27), 0.75: (-13.0, -1.0, 27), 1: (-13.0, -1.0, 27)},
        "to_l": {0: left, 0.4: (6.0, 4.0, 33), 0.72: (6.2, 0.5, 29), 1: (6.2, 0.2, 28.5)},
        "pavise_turn": {0: (0, 0, 0), 0.2: (3, 0, 0), 0.5: (-28, 0, 6), 0.78: (-86, 0, 10), 0.84: (-82, 0, 10), 0.9: (-86, 0, 10), 1: (-86, 0, 10)},
        "pavise": {0: (0, 0, 0), 0.5: (1.5, 0.5, 0), 0.78: (4.0, 1.0, -0.6), 1: (4.0, 1.0, -0.6)},
        # His feet slide out from under him, or his thighs come up and turn the skirt of his coat inside out.
        "foot_r": {0: (0, 0, 0), 0.44: (0, 0, 0), 0.80: (-1.2, 8.6, 0.25), 1: (-1.2, 8.6, 0.25)},
        "foot_l": {0: (0, 0, 0), 0.3: (0, 0, 0), 0.70: (1.6, 7.6, 0.4), 1: (1.6, 7.6, 0.4)}, "tilt_l": {0: (0, 0, 0), 0.3: (0, 0, 0), 0.70: (40, 0, 0), 1: (40, 0, 0)},
    }  # fmt: skip

    # On the walk he holds bow and shield a little away from the legs that swing.
    fig.carry = {"out": (0.2, 0.1, -0.25), "turn": (18, 4, -3.5), "shield": (1.5, 0.1, -0.1), "shield_turn": (1.6, -0.2, 1.4)}

    def walk(m):
        grip = {"r": lambda m, w: spots["butt"]("r", m, w), "l": lambda m, w: w[PAVISE]}
        move = at(m["spine_03"], fig.K["upperarm_r"]) - fig.K["upperarm_r"]
        carried = about(turned(np.radians(fig.carry["turn"])), q, q + move * 0.5 + Z * 0.8 + fig.carry["out"])
        held = about(turned(np.radians(fig.carry["shield_turn"])), left, left + (at(m["spine_03"], fig.K["upperarm_l"]) - fig.K["upperarm_l"]) * 0.5 + Z * 0.8 + fig.carry["shield"])
        return fig.row(m, {"ahead": 12}, grip, {WEAPON: carried, STRING: carried, BOLT: m["pelvis"], PAVISE: held}, "march")
    return finish(fig, fig.march(walk), fig.clip(STRIKE, strike, act), fig.clip(FALL, down_, drop, steady=True), [WEAPON, STRING, BOLT, PAVISE], 17.0)


UNITS = {"pikeman": pikeman, "reislaufer": reislaufer, "tagmatic-soldier": tagmatic_soldier, "crossbowman": crossbowman}

if __name__ == "__main__":
    for unit_ in [a for a in sys.argv[1:] if a != "--draft"] or UNITS:
        UNITS[unit_]()
