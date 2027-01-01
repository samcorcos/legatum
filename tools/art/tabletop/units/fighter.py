#!/usr/bin/env python3
"""Build the 3D map's Fighter: `assets/tabletop/unit-fighter/`.

    python3 tools/art/tabletop/units/fighter.py              write the pack
    python3 tools/art/tabletop/units/fighter.py --out DIR    write it somewhere else

Modelled on the North American P-51D Mustang of 1944, in bare metal with silver wings. `fighter-parts.json`
holds the real aircraft's measurements and their sources, and the build stops if the model strays from them. Needs what propellers.py needs."""
import numpy as np

from prop_fighters import Scale, airscrew, build
from propellers import (DARK, METAL, METAL_PALE, OLIVE, OLIVE_PALE, PI, YELLOW, blade_paint, fold, fuselage_paint, near_to,
                        noise, over, plain, plates, rivets, seam, step, strip_spot, tone, worn)

IN = Scale(0.083, 179)
HUB = IN.at(19.7, 0, 0)
WING = lambda side: -23.3 + np.tan(np.radians(5)) * np.asarray(side)
STUBS = 44.5 + 6.9 * np.arange(6)
GUNS = (81, 88, 95)
U = IN.unit
SILVER = np.array([207, 211, 214.0])


def body_paint(place):
    """The olive anti-glare panel ends at the windscreen."""
    line = lambda y: IN.z(np.interp(IN.middle - y / U, [27, 60, 110, 190, 260, 330, 387], [9, 11.5, 13, 12.5, 11, 10.5, 9]))

    def extra(rgb, p, s, t):
        aft, side, up = IN.inches(p)
        side = np.abs(side)
        rgb = over(rgb, OLIVE, step(127, 125, aft) * step(0, 0.04, p[..., 2] - line(p[..., 1])))
        # The engine's panels, each with its row of fasteners.
        nose = step(98, 97, aft)
        rgb = np.where((nose > 0)[..., None], rivets(seam(rgb, (up - np.interp(aft, [27, 98], [-4, -8])) * U, 0.05, 0.4, 0.2), aft * U, np.abs(up - np.interp(aft, [27, 98], [-6.5, -10.5])) * U, 0.36, 0.28), rgb)
        # The plate round the exhausts, scorched, and soot that thins out over the wing root.
        box = np.maximum(np.abs(aft - 62) - 24, np.abs(up - 4.7) - 3.6)
        rgb = np.where((np.abs(box) < 3)[..., None], seam(rgb, box * U, 0.05, 0.5, 0.25), rgb)
        rgb = over(rgb, [96, 84, 72], 0.5 * step(0.4, -0.4, box))
        soot = step(50, 78, aft) * step(215, 95, aft) * np.exp(-((up - 4.7 + 0.022 * (aft - 80)) / (3.2 + 0.025 * np.maximum(aft - 80, 0))) ** 2)
        rgb = over(rgb, [58, 50, 44], 0.6 * soot * (0.8 + 0.2 * noise(p[..., 1], up, 171, (1.4, 0.2))))
        # The chin's air slot and the cooling holes beside it.
        rgb = over(rgb, DARK * 0.6, step(0.4, -0.2, np.maximum(np.abs(aft - 36) - 3.2, np.abs(up + 10) - 1.6)))
        # A pale fairing where the wing comes in.
        root = up - np.interp(aft, [100, 125, 160, 215, 235], [-19, -11.5, -10.5, -17.5, -20])
        band = step(98, 104, aft) * step(238, 230, aft)
        rgb = np.where((band > 0.5)[..., None], seam(rgb, root * U, 0.05, 0.4, 0.25), rgb)
        rgb = rgb * (1 - 0.3 * band * step(-1, -5, root))[..., None]
        # Under the glass the deck is black, so that no pale seam runs along the sill.
        sill = step(130, 134, aft) * step(229, 222, aft) * step(21.5, 22.5, up)
        rgb = over(rgb, OLIVE * 0.5, 0.8 * sill)
        return rgb * (1 - 0.4 * np.exp(-np.maximum(aft - 27, 0) / 1.2))[..., None]
    return fuselage_paint(place, line, 111, list(IN.y([31, 52, 98, 128, 238, 263, 290, 318, 345])), base=SILVER, sides=METAL, extra=extra, pale=METAL_PALE)


def canopy_paint(glass):
    """A frameless bubble behind a framed windscreen. What is inside is painted as it shows through: the pilot, the seat's armour
    and the coaming."""
    def color(s, t):
        p = glass(s, t - 0.5)
        aft, side, up = IN.inches(p)
        wide = np.abs(side)
        rgb = np.array([34, 50, 60.0]) + np.array([14, 18, 20.0]) * noise(p[..., 1], p[..., 0], 51, (0.9, 0.5))[..., None]
        # Light from the open sky falls through the back of it.
        rgb = over(rgb, [92, 112, 118], 0.45 * step(196, 222, aft))
        rgb = over(rgb, [58, 60, 48], step(183, 184, aft) * step(191, 190, aft) * step(9.5, 8.5, wide))
        rgb = over(rgb, [30, 32, 30], step(156, 154, aft) * step(9, 8, wide))
        head = np.hypot((aft - 172) / 6.6, side / 5.6)
        rgb = over(rgb, [70, 62, 44], step(16.5, 15, np.hypot((aft - 175) / 0.75, side)) * step(9.5, 8.5, wide))
        rgb = over(rgb, [104, 78, 54], step(1.05, 0.9, head))
        rgb = over(rgb, [196, 148, 116], step(1.0, 0.88, head) * step(168.5, 167.5, aft))
        rgb = over(rgb, [226, 196, 92], step(1.0, 0.88, np.hypot((aft - 176) / 4, (wide - 6.2) / 1.6)) * 0.4)
        # One narrow streak of sky along each shoulder, and a soft one at the sill.
        rgb = over(rgb, [206, 224, 228], 0.75 * np.exp(-(((t - 0.31) / 0.022) ** 2)) * step(150, 156, aft) * step(218, 204, aft))
        rgb = over(rgb, [170, 196, 206], 0.4 * np.exp(-(((t - 0.72) / 0.03) ** 2)) * step(150, 158, aft) * step(214, 200, aft))
        frame = np.minimum(np.abs(aft - 149.5) - 0.9, np.where(aft < 149, np.abs(wide - np.interp(aft, [131, 149], [4.5, 7.5])) - 0.6, 9))
        frame = np.minimum(frame, np.minimum(aft - 132.4, np.minimum(t, 1 - t) * 60 - 2.6))
        frame = np.minimum(frame, 226 - aft)
        frame = over(tone(OLIVE * 1.05, p[..., 1], up * U, 53), OLIVE_PALE, 0.35 * np.exp(-((frame + 0.4) / 0.5) ** 2)), step(0.25, -0.15, frame)
        return over(rgb, frame[0], frame[1])
    return color


def fighter(m):
    near = m.near

    # ---- the body: a round nose that grows a deep chin, slab sides, and a taper to an upright stern
    body = IN.hull([(25.6, 14.3, 0, 14.4, 14.8, 2, 2), (31, 15.4, 0, 15.6, 20.6, 2.1, 2.2), (42, 16.6, 0, 17.2, 24, 2.2, 2.4), (62, 17.6, 0, 18.6, 27, 2.3, 2.7),
                    (98, 17.9, 0, 21.3, 29.4, 2.4, 2.9), (131, 17.9, 0, 23.4, 30, 2.4, 3), (165, 17.6, 1, 23.0, 30.8, 2.4, 3), (200, 17.0, 2, 22.4, 30, 2.4, 2.8),
                    (232, 15.0, 3, 20.8, 28, 2.3, 2.5), (266, 12.3, 4, 18.2, 24.4, 2.2, 2.3), (315, 8.2, 6, 14.2, 20, 2.1, 2.1), (350, 4.4, 6.5, 11, 14.6, 2, 2), (372, 1.0, 5, 8, 9.4, 2, 2)])
    s = [25.6, 28, 32, 42, 62, 98, 131, 165, 200, 232, 266, 315, 350, 372] if near else [25.6, 33, 62, 131, 200, 266, 372]
    k = 10 if near else 6
    m.skin("body", body, body.share(s), np.linspace(-1, 1, 2 * k + 1), (346 * U * 25, 176), body_paint(body), fold, None, 50, 95)

    # ---- spinner and a four-bladed screw with cuffs and yellow tips
    def nose(s, t):
        rgb = tone(METAL, 2.4 * s, 6 * t, 121, 0.1)
        rgb = rivets(seam(rgb, (s - 0.2) * 2.2, 0.05, 0.4), 6 * t, np.abs(s - 0.12) * 2.2, 0.3, 0.3)
        return over(rgb, METAL_PALE, 0.4 * step(0.7, 1, s))
    m.sheet.ask("nose", (56, 100), nose)
    ahead = lambda aft: (19.7 - aft) * U
    cone = [(27.4, 14.4), (26.6, 14.6), (21, 14.0), (14, 11.8), (7, 8.2), (2.4, 4.4), (0.5, 1.8), (0, 0)]
    cone = cone if near else [cone[i] for i in (1, 3, 5, 7)]
    m.turned("nose", HUB, (0, 1, 0), [(ahead(a), r * U) for a, r in cone], 20 if near else 10, strip_spot([1 - a / 27.4 for a, r in cone]), 60, 110)
    m.sheet.ask("blade", (24, 110), blade_paint(np.array([52, 51, 50.0]), YELLOW, 123))
    blade = [(12, 3.0, -3.0), (22, 3.7, -4.6), (28, 3.4, -4.4), (42, 4.0, -5.6), (56, 3.8, -5.2), (64, 2.8, -4.0), (67, 0.8, -1.6)]
    airscrew(m, "blade", HUB, 4, np.radians(24), [(r * U, a * U, b * U) for r, a, b in (blade if near else [blade[i] for i in (0, 3, 5, 6)])], 0.2)

    # ---- the canopy
    glass = IN.hull([(130, 6.2, 22, 1.4, 3, 2.4, 2), (138, 10.0, 21.5, 7.2, 3, 2.5, 2), (149.5, 12.4, 21, 14.6, 3, 2.3, 2), (160, 13.2, 21, 15.6, 3, 2.1, 2), (174, 13.2, 21, 15.0, 3, 2, 2),
                     (190, 12.0, 21, 12.6, 3, 2, 2), (206, 9.6, 21.2, 8.6, 3, 2, 2), (220, 6.0, 22, 3.6, 3, 2, 2), (229, 1.4, 22.6, 0.6, 3, 2, 2)])
    s = [130, 138, 149, 150, 160, 174, 190, 206, 220, 229] if near else [130, 149.5, 168, 200, 229]
    m.skin("canopy", glass, glass.share(s), np.linspace(-0.5, 0.5, 13 if near else 7), (99 * U * 26, 110), canopy_paint(glass), lambda s, t: (s, t + 0.5), None, 50, 235)
    if near:  # The aerial behind it.
        m.sheet.ask("mast", (6, 16), plain(OLIVE * 1.05, 55))
        m.bar("mast", IN.at(262, 0, 21), IN.at(266, 0, 39), (0.17, 0.05), sides=4, taper=0.6, cap=True)

    # ---- the wing: a kink at the root ahead, square tips a little rounded
    front = {0: 100, 17: 102, 24: 106, 36: 109.5, 52: 112.8, 205: 123.4, 213: 125, 217.5: 128.5, 220.6: 135, 222: 143}
    back = {0: 221, 15: 220, 19: 214, 25: 208.5, 34: 206, 214: 172.3, 217: 170, 220: 160, 222: 143}
    edges = IN.edges(front, back)

    def top(rgb, a, y, c, edge):
        side, aft = a / U, IN.middle - y / U
        rgb = mix_metal(rgb, a, y, side - 27 - 3 * (2 * c - 1) ** 2)
        # Flap, aileron with its tab, the gun bays and the walkway's worn edge.
        flap = np.interp(side, [24, 133, 214], [190, 176, 160])
        rgb = np.where(((side > 24) & (side < 214))[..., None], seam(rgb, (aft - flap) * U, 0.075, 0.62, 0.25), rgb)
        # Bare flaps and ailerons against silver-painted wings.
        cut = np.where(aft > flap, 1.0, 0.0)
        rgb *= (1 - 0.14 * cut)[..., None]
        for x in (24, 133, 214):
            rgb = np.where((cut > 0)[..., None], seam(rgb, (side - x) * U, 0.07, 0.6, 0.2), rgb)
        tab = np.maximum(np.abs(side - 172) - 17, np.abs(aft - (np.interp(side, [34, 214], [206, 172.3]) - 3.4)) - 3)
        rgb = np.where((np.abs(tab) < 2)[..., None], seam(rgb, tab * U, 0.05, 0.4, 0.1), rgb)
        bay = np.maximum(np.abs(side - 88) - 15, np.abs(aft - 146) - 12)
        rgb = np.where((np.abs(bay) < 3)[..., None], rivets(seam(rgb, bay * U, 0.05, 0.5, 0.25), (side + aft) * U, np.abs(bay + 1.8) * U, 0.34, 0.25), rgb)
        # Powder stains behind the muzzles.
        smoke = np.exp(-((near_to(side, GUNS) / 2.2) ** 2)) * step(170, 118, aft)
        return over(rgb, [48, 46, 40], 0.4 * smoke)

    def mix_metal(rgb, a, y, edge):
        # The bare fairing at the root is a narrow band: a wide one runs into the pale stand and the wing looks cut off.
        share = step(0.4, -0.4, edge)[..., None]
        return seam(rgb * (1 - share) + tone(METAL, y, a, 133, 0.1) * share, edge * U, 0.05, 0.4, 0.2)

    def under(rgb, a, y, c, edge):
        side, aft = a / U, IN.middle - y / U
        well = np.minimum(np.hypot((side - 24) / 1.1, aft - 118) - 15, np.maximum(np.abs(side - 52) - 28, np.abs(aft - 124) - 4.5))
        rgb = np.where((np.abs(well) < 3)[..., None], seam(rgb, well * U, 0.06, 0.6, 0.2), rgb)
        chute = np.maximum(np.abs(near_to(side, GUNS)) - 1.3, np.abs(aft - 146) - 3)
        return over(rgb, DARK, 0.85 * step(0.4, -0.2, chute))
    joints = [v * U for v in (45, 104, 160, 191)]
    m.wing("wing", lambda a, y, h: np.stack([a, y, IN.z(WING(a / U)) + h], -1), 222 * U, edges, lambda a: np.interp(a / U, [0, 24, 214, 222], [1.12, 1.04, 0.42, 0.3]),
           [v * U for v in ([12, 17, 22, 28, 40, 90, 150, 205, 212, 217, 220.4, 221.95] if near else [12, 24, 52, 205, 217, 221.8])],
           (plates(SILVER, METAL_PALE, 131, joints, (0.16,), top, 0.1), plates(METAL, METAL_PALE, 135, joints, (0.16, 0.75), under, 0.1)), 23, gloss=70, root=12 * U,
           chord=[1, 0.82, 0.56, 0.32, 0.14, 0.04, 0] if near else [1, 0.5, 0.12, 0])

    # ---- tailplane and fin
    tail_front = {0: 311, 8: 314.8, 67: 325.4, 74: 328, 78: 332, 79: 338}
    tail_back = {0: 364, 8: 362.7, 72: 357, 75.5: 354, 78: 346, 79: 338}

    def tail_paint(rgb, a, y, c, edge):
        side, aft = a / U, IN.middle - y / U
        rgb = seam(rgb, (aft - 346.5) * U, 0.07, 0.62, 0.25)
        tab = np.maximum(np.abs(side - 32) - 16, np.abs(aft - np.interp(side, [8, 72], [359.5, 354])) - 2.4)
        return np.where((np.abs(tab) < 2)[..., None], seam(rgb, tab * U, 0.05, 0.4, 0.1), rgb)
    m.wing("tail", lambda a, y, h: np.stack([a, y, IN.z(13.4) + h], -1), 79 * U, IN.edges(tail_front, tail_back), lambda a: np.interp(a / U, [0, 79], [0.46, 0.22]),
           [v * U for v in ([0, 8, 40, 67, 74, 77.5, 78.95] if near else [0, 67, 75.5, 78.9])], (plates(SILVER, METAL_PALE, 141, [v * U for v in (22, 44, 66)], (0.3,), tail_paint, 0.1), None), 23, gloss=70,
           chord=[1, 0.6, 0.25, 0.06, 0] if near else [1, 0.4, 0])
    low = -4.4
    fin_front = {-4.4: 368, 2: 361, 15: 340, 20: 318, 20.8: 294, 23.4: 304, 26: 320, 28: 329.5, 31: 333, 62.5: 343.6, 66.3: 347, 68.4: 353}
    fin_back = {-4.4: 374, -1.5: 383, 5.8: 387.3, 16.8: 386.5, 55: 378.6, 64: 376.4, 67.2: 373.5, 68.4: 368}
    lift = lambda d: {k - low: v for k, v in d.items()}

    def fin_paint(a, y, c, edge):
        aft, up = IN.middle - y / U, a / U + low
        rgb = tone(SILVER, y, a, 151, 0.1)
        # The rudder has a balance horn and a trim tab.
        hinge = np.where(up > 58, 356, 361.6)
        rudder = step(-0.3, 0.3, aft - hinge)
        rgb = rgb * (1 - rudder[..., None]) + tone(METAL, y, a, 153, 0.1) * rudder[..., None]
        rgb = rivets(seam(rgb, (aft - hinge) * U, 0.07, 0.6, 0.25), a, np.abs(aft - hinge + 3) * U, 0.4)
        rgb = seam(rgb, near_to(up, (24, 41, 58)) * U, 0.05, 0.32, 0.15)
        tab = np.maximum(np.abs(aft - np.interp(up, [17, 55], [383, 375.2])) - 2.6, np.abs(up - 34) - 13)
        rgb = np.where((np.abs(tab) < 2)[..., None], seam(rgb, tab * U, 0.05, 0.45, 0.1), rgb)
        return worn(rgb, edge, METAL_PALE, 155, y, a, 0.14, 0.6)
    m.wing("fin", lambda a, y, h: np.stack([h, y, IN.z(low) + a], -1), 72.8 * U, IN.edges(lift(fin_front), lift(fin_back)), lambda a: np.interp(a / U, [0, 3, 30, 72.8], [0.02, 0.3, 0.36, 0.18]),
           [v * U for v in ([0, 3, 10.2, 21, 25.2, 27.8, 30.4, 32.4, 35.4, 59.4, 66.9, 70.7, 72.6] if near else [0, 6, 21, 25.2, 32.4, 66.9, 72.6])], (fin_paint, None), 23, mirror=False, gloss=70,
           chord=[1, 0.6, 0.25, 0.06, 0] if near else [1, 0.4, 0])

    # ---- the radiator's scoop: a mouth that stands clear of the belly, a deep middle, and a door at the back
    scoop = IN.hull([(155, 14.6, -31.6, 0.8, 9.6, 3, 3), (159, 15.4, -31.2, 1.8, 11.2, 3, 3), (182, 16.0, -29, 5, 14.8, 3, 3), (205, 15.0, -27, 5, 14.8, 3, 2.8),
                     (232, 12.4, -24, 5, 12.4, 3, 2.6), (256, 9.4, -20.5, 3, 7, 3, 2.4), (270, 6, -18.5, 2, 2, 3, 2.2)])

    def scoop_paint(s, t):
        p = scoop(s, t)
        aft, side, up = IN.inches(p)
        rgb = tone(METAL, p[..., 1], 5 * t, 161, 0.1)
        rgb = rivets(seam(rgb, near_to(aft, (176, 206, 240)) * U, 0.055, 0.45), 5 * t, np.abs(near_to(aft, (176, 206, 240))) * U - 0.2, 0.36)
        rgb = over(rgb, DARK * 0.8, step(1.0, 0.4, np.maximum(np.abs(aft - 251) - 3, np.abs(side) - 7)))
        rgb = over(rgb, METAL_PALE, 0.7 * step(158.5, 156, aft))
        return rgb * (1 - 0.25 * step(0.8, 0.5, t))[..., None]
    t = np.linspace(-1, 1, 17 if near else 9)
    m.skin("scoop", scoop, scoop.share([155, 159, 182, 205, 232, 256, 270] if near else [155, 182, 214, 270]), t, (115 * U * 20, 60), scoop_paint, fold, None, 50, 95)
    lip = scoop(0.0, t)
    m.sheet.ask("dark", (10, 10), plain(DARK * 0.6, 163, 0.05))
    m.add(np.concatenate([lip, [lip.mean(0) - [0, 0.5, 0]]]), [(j, j + 1, len(t)) for j in range(len(t) - 1)], "dark",
          np.full((len(t) + 1, 2), 0.5), np.repeat([lip.mean(0) - [0, 5, 0]], len(t) + 1, 0), 20, 10)

    # ---- six short exhausts a side, and three gun barrels that barely show
    m.sheet.ask("rust", (24, 16), lambda s, t: over(tone(np.array([112, 82, 66.0]), 3 * s, 3 * t, 165, 0.25), DARK * 0.6, step(0.8, 0.9, s)))
    if near:
        for aft in STUBS:
            x = float(body(body.share(aft), 0.42)[0]) / U
            m.bar("rust", IN.at(aft - 1.2, x - 2.5, 4.4), IN.at(aft + 2.6, x + 3.4, 5.4), (0.22, 0.15), along=(0, 0, 1), sides=6, mirror=True, taper=0.9, cap=True, spot=((0.1, 0.1), (0.95, 0.9)), gloss=60)
    else:
        x = float(body(body.share(62), 0.42)[0]) / U
        m.bar("rust", IN.at(42, x - 0.6, 4.6), IN.at(82, x + 0.6, 4.8), (0.2, 0.2), (0, 0, 1), mirror=True, spot=((0.1, 0.1), (0.6, 0.9)))
    if near:
        for x in GUNS:
            y = float(edges(np.array(x * U))[1])
            at = np.array([x * U, y, float(IN.z(WING(x)))])
            m.bar("dark", at - [0, 0.4, 0], at + [0, 0.12, 0], (0.11, 0.11), (1, 0, 0), sides=6, mirror=True, cap=True, gloss=90)


# As biplane.py has it: heavier and faster, so a longer, flatter dive and a harder roll as it breaks away.
STRIKE = [(0, 0, 0, 0, 0, 0, 0), (0.13, -8, 34, 6, 0.9, -1.4, 1.1), (0.26, 14, 10, 3, 0.5, 1.8, -0.6), (0.35, 18, 0, 0, 0, 3.2, -1.6),
          (0.385, 16.4, 1, 0.5, 0.06, 2.8, -1.5), (0.42, 17.4, -1.4, -0.4, -0.06, 3.1, -1.6), (0.46, 15, -3, -1, -0.1, 2.9, -1.4), (0.62, -14, -42, -9, -1.2, 1.6, 0.9),
          (0.77, -5, -23, -5, -0.8, 0.1, 0.9), (0.9, 1.5, 5, 1, 0.1, -0.3, 0.1), (1, 0, 0, 0, 0, 0, 0)]
# Hit in one wing: that wing drops, it slides off over it with its nose down, strikes, slews round and lies on its belly.
FALL = [(0, 0, 0, 0, 0, 0, 0), (0.1, -8, 11, -3, -0.4, -0.3, 0.6), (0.28, 5, -24, -9, -0.7, 0.4, -1.4), (0.48, 27, -50, -30, -1.4, 0.8, -7.5),
        (0.62, 27, -30, -46, -1.2, 0.6, -14), (0.73, 9, -10, -54, -0.8, 0.2, -13), (0.86, 6, -9, -58, -0.8, 0.2, -18), (1, 5, -9, -59, -0.8, 0.2, -18)]

if __name__ == "__main__":
    build("fighter", fighter, IN, -1, STRIKE, FALL, __doc__)
