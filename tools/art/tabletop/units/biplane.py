#!/usr/bin/env python3
"""Build the 3D map's Biplane: `assets/tabletop/unit-biplane/`.

    python3 tools/art/tabletop/units/biplane.py              write the pack
    python3 tools/art/tabletop/units/biplane.py --out DIR    write it somewhere else

Modelled on the Sopwith F.1 Camel of 1917, in the painting's colours: cream cloth, olive body, orange struts. `biplane-parts.json`
holds the real aircraft's measurements and their sources, and the build stops if the model strays from them. Needs what propellers.py needs."""
import numpy as np

from prop_fighters import Scale, airscrew, build, wires
from propellers import (CREAM, CREAM_DARK, DARK, LEATHER, OLIVE, OLIVE_PALE, PI, RUBBER, WOOD, around, blade_paint, disc_spot, fold,
                        near_to, noise, over, plain, rivets, seam, step, strip_spot, tone, worn)

IN = Scale(0.1088, 66)
HUB = IN.at(4.5, 0, 0)
BRASS = np.array([176, 140, 74.0])
STEEL = np.array([150, 146, 136.0])
# The lower wing rises five degrees; the upper is flat.
LOWER = lambda side: -15.3 + np.tan(np.radians(5)) * np.asarray(side)
UPPER = 45.0
STAGGER = 18.6


def cloth(seed, front, hinge=None, joints=(), shade=1.0, every=11.5):
    """Doped linen: it sinks between the ribs, a pale tape lies over each, and riblets stiffen the front edge."""
    ribs = np.arange(-1, 18) * every * IN.unit

    def color(a, y, c, edge):
        d = near_to(a, ribs) / IN.unit
        aft = (front - y) / IN.unit  # Inches behind the front edge.
        rgb = tone(CREAM * shade, a, y, seed, 0.07)
        rgb = rgb * (1 + 0.05 * np.sin(2 * PI * d / every) - 0.03 * np.cos(2 * PI * d / every))[..., None]
        half = near_to(a, ribs + every * IN.unit / 2) / IN.unit
        rgb = over(rgb, CREAM_DARK, 0.4 * np.clip(1.4 - np.abs(half) / 0.6, 0, 1) * step(11, 8, aft))
        rgb = over(rgb, [240, 224, 190], 0.55 * step(1.5, 0.9, np.abs(d)))
        rgb = over(rgb, CREAM_DARK, 0.42 * np.clip(1.5 - np.abs(np.abs(d) - 1.5) / 0.45, 0, 1))
        stain = 0.5 + 0.5 * noise(a, y, seed + 7, (1.9, 1.3))
        rgb = over(rgb, CREAM_DARK, 0.18 * np.exp(-edge / 0.5) + 0.17 * stain**3)
        # The spars show faintly.
        for spar in (0.13, 0.62):
            rgb = over(rgb, CREAM_DARK, 0.25 * np.exp(-((c - spar) / 0.015) ** 2))
        for joint in joints:
            rgb = seam(rgb, a - joint * IN.unit, 0.06, 0.45, 0.2)
        if hinge:
            inner, at = hinge
            on = a / IN.unit > inner - 0.8
            rgb = np.where(on[..., None], seam(rgb, (aft - at) * IN.unit, 0.06, 0.55, 0.2), rgb)
            rgb = np.where((aft > at)[..., None], seam(rgb, a - inner * IN.unit, 0.06, 0.55, 0.2), rgb)
        return worn(rgb, edge, [246, 230, 194], seed + 9, a, y, 0.16, 0.6)
    return color


def biplane(m):
    near, u = m.near, IN.unit

    # ---- the body: round behind the cowling, then a flat-sided box under a rounded deck, to an upright edge at the stern
    body = IN.hull([(22.5, 19.4, 0, 20.0, 18.5, 2, 2.2), (32, 17.2, 6, 15.8, 23, 2, 3), (44, 13.8, 13.5, 11.0, 30.6, 2.1, 6),
                    (60, 13.0, 14.9, 9.9, 32.0, 2.1, 8), (75, 12.8, 14.9, 9.9, 32.0, 2.1, 8), (100, 12.0, 13.6, 7.6, 28.7, 2, 8),
                    (130, 10.5, 12.2, 5.0, 24.8, 2, 8), (165, 7.9, 10.4, 2.1, 20.0, 2, 8), (188, 5.0, 8.7, 0.9, 16.4, 2, 7), (203, 0.7, 7.5, 0.4, 14, 2, 6)])
    c0, c1 = 53.5, 73.5
    mid, long, half = float(body.share((c0 + c1) / 2)), float(body.share(c1) - body.share(c0)) / 2, 0.27

    def body_paint(s, t):
        p = body(s, t)
        aft, side, up = IN.inches(p)
        y, side = p[..., 1], np.abs(side)
        run = p[..., 2] + 0.4 * np.abs(p[..., 0])
        rgb = tone(OLIVE, y, run, 11, 0.1)
        # Metal as far as the cockpit, plywood round it, and cloth behind, drawn over the four long rails.
        ply, linen = step(45.6, 46.2, aft) * step(100.4, 99.8, aft), step(99.8, 100.4, aft)
        rgb = over(rgb, tone(OLIVE * [1.1, 0.95, 0.78], y * 0.4, run, 12, 0.13), ply)
        rail = np.minimum(np.abs(up - np.interp(aft, [46, 100, 203], [14.9, 13.6, 7.5])), np.abs(up - np.interp(aft, [46, 75, 203], [-15.5, -15.5, -5.5])))
        posts = np.abs(near_to(aft, (118, 136, 154, 171, 187)))
        rgb = over(rgb, OLIVE_PALE, linen * 0.3 * np.maximum(np.exp(-(rail / 1.0) ** 2), 0.6 * np.exp(-(posts / 1.1) ** 2)))
        rgb = rgb * (1 - 0.12 * linen * (np.exp(-((rail - 2.6) / 1.4) ** 2) + 0.7 * np.exp(-((posts - 2.8) / 1.5) ** 2)))[..., None]
        # Stringers under the cloth of the deck.
        deck = linen * step(0.0, 1.0, up - np.interp(aft, [100, 203], [13.6, 7.5]))
        rgb = rgb * (1 - 0.13 * deck * (0.5 + 0.5 * np.cos(2 * PI * t * 16)))[..., None]
        # The inspection plate and the joints of the metal.
        plate = np.hypot((aft - 35) / 8.5, (up + 3) / 9.5) - 1
        flat = step(44, 43, aft)
        rgb = np.where((flat > 0)[..., None], rivets(seam(rgb, plate * 0.9, 0.05, 0.5, 0.25), np.arctan2(up + 3, aft - 35) * 1.05, np.abs(plate * 0.9) - 0.14, 0.28), rgb)
        rgb = seam(rgb, near_to(aft, (45.9, 100.1)) * u, 0.06, 0.45, 0.2)
        rgb = np.where((ply + flat > 0)[..., None], seam(rgb, (up - 14.9) * u, 0.05, 0.4, 0.2), rgb)
        rgb = np.where((ply > 0)[..., None], rivets(rgb, up * u, np.abs(near_to(aft, (47.5, 60, 80, 98.5))) * u, 0.42, 0.25), rgb)
        # Castor oil off the rotary: a dark, glossy wash along the belly and the flanks.
        oil = step(150, 30, aft) * step(6, -15, up) * (0.55 + 0.45 * noise(y, run, 17, (2.4, 0.5)))
        rgb = over(rgb, [66, 56, 38], 0.42 * oil)
        rgb = rgb * (1 - 0.4 * np.exp(-np.abs(up + 14) / 4) * step(36, 41, aft) * step(98, 93, aft))[..., None]
        rgb = over(rgb, OLIVE_PALE, 0.35 * np.clip(noise(y, run, 19, (0.4, 0.4)) - 0.5, 0, 1) * 2)
        out = np.hypot((s - mid) / long, t / half)
        return rgb * (1 - 0.4 * np.exp(-np.maximum(out - 1.05, 0) / 0.12))[..., None]

    if near:
        t = np.array([-1, -0.86, -0.77, -0.73, -0.62, -0.5, -0.4, -half, -half * 0.55, 0, half * 0.55, half, 0.4, 0.5, 0.62, 0.73, 0.77, 0.86, 1])
        s = body.share([22.5, 27, 33, 39, 46, c0, 59, 68, c1, 82, 100, 122, 145, 168, 188, 203])
        (i0, i1), (j0, j1) = (5, 8), (7, 11)

        def oval(S, T):
            S, T = S.copy(), T.copy()
            for i in range(i0, i1 + 1):
                for j in range(j0, j1 + 1):
                    if i in (i0, i1) or j in (j0, j1):
                        a, b = (i - i0) / (i1 - i0) * 2 - 1, (j - j0) / (j1 - j0) * 2 - 1
                        r = max(abs(a), abs(b)) / np.hypot(a, b)
                        S[i, j], T[i, j] = mid + long * a * r, half * b * r
            return S, T
        hole = lambda i, j: i0 <= i < i1 and j0 <= j < j1
    else:
        t, s, oval, hole = np.array([-1, -0.77, -0.5, -0.22, 0, 0.22, 0.5, 0.77, 1]), body.share([22.5, 33, 46, 75, 130, 203]), None, None
    m.skin("body", body, s, t, (180 * u * 24, 150), body_paint, fold, hole, 40, 60, move=oval)

    # ---- the cockpit: a padded leather rim, a dark well and the pilot
    n = 13 if near else 9
    a = np.linspace(0, 2 * PI, n)
    rim = lambda grow, lift: body(mid + long * grow * np.cos(a), half * grow * np.sin(a)) + np.array([0, 0, lift])
    m.sheet.ask("lip", (24, 48), plain(np.array([112, 62, 40.0]), 31, 0.2))
    m.sheet.ask("well", (12, 12), plain(DARK * 0.6, 32, 0.05))
    rows = [rim(1.12, -0.03), rim(1.07, 0.17), rim(0.95, 0.14), rim(0.9, -0.3)] if near else [rim(1.1, 0.02), rim(0.95, 0.12)]
    faces = [f for i in range(len(rows) - 1) for j in range(n - 1) for f in ((i * n + j, i * n + j + 1, (i + 1) * n + j + 1), (i * n + j, (i + 1) * n + j + 1, (i + 1) * n + j))]
    m.add(np.concatenate(rows), faces, "lip", np.concatenate([np.stack([np.full(n, i / 3), np.abs(np.linspace(-1, 1, n))], -1) for i in range(len(rows))]),
          np.concatenate([rim(1.02, -0.4)] * len(rows)), 70, 90)
    floor = body(mid, 0.0) - [0, 0, 1.5 if near else 0]
    m.add(np.concatenate([rows[-1], [floor]]), [(j, j + 1, n) for j in range(n - 1)], "well", np.full((n + 1, 2), 0.5), np.repeat([floor - [0, 0, 9]], n + 1, 0), 20, 10)

    def head(s, t):
        # Leather helmet, a pale face ahead (t = 0) and dark goggles. s runs from the neck to the crown.
        rgb = tone(LEATHER * [0.8, 1.35, 1.35], 3 * s, 5 * t, 33, 0.16)
        rgb = seam(rgb, (t - 0.62) * 3, 0.06, 0.35)
        face = step(0.27, 0.23, t) * step(0.68, 0.64, s) * step(0.1, 0.16, s)
        rgb = over(rgb, [206, 150, 116], face)
        rgb = over(rgb, [48, 40, 36], step(0.33, 0.31, t) * step(0.42, 0.46, s) * step(0.7, 0.66, s))
        lens = np.hypot((t - 0.13) / 0.085, (s - 0.56) / 0.1)
        return over(rgb, [150, 176, 182], step(1.05, 0.9, lens))
    m.sheet.ask("head", (44, 40), head)
    r = 5.4 * u
    ring = [(-1.0, 0.62), (-0.55, 0.9), (0.05, 1.0), (0.6, 0.8), (0.92, 0.4), (1.02, 0)] if near else [(-1, 0.6), (0.1, 1.0), (1.02, 0)]
    m.turned("head", IN.at(66.5, 0, 30), (0, 0, 1), [(h * r, w * r) for h, w in ring], 10 if near else 6,
             lambda k, x: ((ring[k][0] + 1) / 2.02, abs(((x / PI) + 1.5) % 2 - 1)), 60, 70)
    m.sheet.ask("coat", (20, 20), plain(np.array([92, 58, 38.0]), 35, 0.2))
    chest = [(-0.75, 1.0), (0.0, 1.08), (0.42, 0.62), (0.55, 0.36)] if near else [(-0.7, 1.0), (0.5, 0.5)]
    m.turned("coat", IN.at(67.5, 0, 22), (0, 0, 1), chest, 10 if near else 6, lambda k, x: (0.5 + 0.4 * np.sin(x), 0.2 + 0.2 * k), 60, 40)

    # ---- the cowling, and a nine-cylinder rotary close behind the propeller
    rows = [(24.3, 19.5), (23.6, 20.7), (15, 20.7), (10.6, 20.2), (8.6, 18.6), (7.8, 16.8), (8.4, 15.4), (13.5, 15.2)]
    if not near:
        rows = [rows[i] for i in (1, 3, 5, 7)]
    ahead = lambda aft: (4.5 - aft) * u

    def cowl(s, t):
        aft = 24.3 - s * 16.5 * 1.1
        rgb = tone(OLIVE * 1.08, 6 * s, 9 * t, 41, 0.1)
        rgb = seam(rgb, (aft - 21.4) * u, 0.05, 0.4, 0.25)
        rgb = rivets(rgb, 7 * t, np.abs(aft - 20.2) * u, 0.4, 0.3)
        rgb = seam(rgb, near_to(t, (0.36, 0.78)) * 7, 0.05, 0.45, 0.2)
        rgb = over(rgb, [66, 56, 38], 0.35 * step(0.55, 0.95, t) * (0.6 + 0.4 * noise(6 * s, 9 * t, 43, (2, 0.5))))
        rgb = over(rgb, OLIVE_PALE * 1.12, 0.7 * np.exp(-((aft - 9.2) / 1.0) ** 2))
        return over(rgb, DARK * 0.6, step(0.93, 0.97, s))

    sides = 24 if near else 12
    m.sheet.ask("cowl", (56, 150), cowl)
    m.turned("cowl", HUB, (0, 1, 0), [(ahead(a), r * u) for a, r in rows], sides,
             strip_spot([min((24.3 - a) / 18.15, 1) if i < len(rows) - 1 else 1 for i, (a, r) in enumerate(rows)]), 50, 90)

    def engine(s, t):
        # The back plate and, for the far copy, the cylinders too.
        x, y = 2 * s - 1, 2 * t - 1
        r, a = np.hypot(x, y), np.arctan2(x, -y)
        k = np.abs(((a * 9 / (2 * PI)) % 1) - 0.5) * 2
        barrel = np.clip((0.3 - k * r) * 9, 0, 1) * step(0.3, 0.36, r)
        rgb = over(np.broadcast_to(DARK * 0.6, r.shape + (3,)), STEEL * 0.95, barrel)
        rgb = rgb * (1 - 0.35 * barrel * (0.5 + 0.5 * np.sin(r * 70)))[..., None]
        return over(rgb, STEEL * 1.12, step(0.34, 0.31, r)) * (1 - 0.35 * step(0.86, 1, r))[..., None]
    m.sheet.ask("engine", (84, 84), engine)
    m.turned("engine", HUB, (0, 1, 0), [(ahead(16.5), 15.4 * u), (ahead(15.5 if near else 14), 0)], sides, disc_spot([1, 0]), 40, 60)

    def barrel(s, t):
        rgb = tone(STEEL, 2 * s, 4 * t, 45, 0.08) * (0.72 + 0.4 * np.sin(PI * s))[..., None]
        rgb = rgb * (1 - 0.42 * (np.sin(t * 2 * PI * 9) > 0.1) * step(0.12, 0.16, t) * step(0.93, 0.88, t))[..., None]
        return over(rgb, BRASS, step(0.9, 0.94, t))
    m.sheet.ask("barrel", (20, 44), barrel)
    m.sheet.ask("steel", (20, 20), plain(STEEL * 1.05, 46, 0.1))
    if near:
        for i in range(9):
            b = 2 * PI * (i + 0.5) / 9
            out = np.array([np.sin(b), 0, np.cos(b)])
            m.bar("barrel", HUB + out * 4.4 * u + [0, ahead(12.4), 0], HUB + out * 14.6 * u + [0, ahead(12.4), 0], (2.5 * u, 2.5 * u), sides=6, gloss=110, taper=1.05, cap=True)
            # The induction pipe up the front of each.
            m.bar("steel", HUB + out * 4.6 * u + [0, ahead(10.2), 0], HUB + out * 13.6 * u + [0, ahead(9.7), 0], (0.5 * u, 0.5 * u), sides=3, gloss=140)
    case = [(16, 5.6), (10.4, 5.6), (9.4, 4.4), (8.6, 2.6), (3.6, 2.6)] if near else [(15, 5.4), (9.4, 4.6), (4.2, 2.8)]
    m.turned("steel", HUB, (0, 1, 0), [(ahead(a), r * u) for a, r in case], 12 if near else 6, lambda k, x: (0.5 + 0.4 * np.sin(x), 0.1 + 0.2 * k), 40, 120)
    m.sheet.ask("boss", (16, 16), plain(BRASS, 48, 0.12))
    m.turned("boss", HUB, (0, 1, 0), [(ahead(6.2), 3.9 * u), (ahead(2.6), 3.9 * u), (ahead(2.2), 2.2 * u), (ahead(0), 1.5 * u), (ahead(-0.2), 0)] if near else [(ahead(6.2), 4 * u), (ahead(2.6), 3.8 * u), (ahead(0), 0)],
             10 if near else 6, lambda k, x: (0.5 + 0.4 * np.sin(x), 0.1 + 0.2 * k), 40, 120)

    # A wooden screw: the front edge nearly straight, the back edge full at two thirds of its length.
    m.sheet.ask("blade", (26, 110), blade_paint(WOOD, None, 47))
    blade = [(2.6, 1.9, -1.9), (9, 2.3, -2.9), (19, 2.6, -5.0), (31, 2.7, -6.6), (41, 2.3, -6.4), (48, 1.0, -4.8), (51, -1.2, -2.6)]
    if not near:
        blade = [blade[i] for i in (0, 2, 4, 6)]
    airscrew(m, "blade", HUB, 2, np.radians(38), [(r * u, a * u, b * u) for r, a, b in blade], 0.2)

    # ---- the wings: raked tips, ailerons on both, and the cut in the upper one over the pilot
    front = {0: 0, 146.8: 0, 153.7: 3.2, 159.2: 11.5, 163.9: 21.8, 167.1: 34.8, 168: 43.2}
    back = {157.4: 54, 163.9: 52, 167.3: 47.9, 168: 43.2}
    cut = {0: 39.5, 6: 40.4, 10: 43.2, 12.6: 47, 13.8: 51.5, 15.4: 54}
    lead = 20.3
    shifted = lambda d, by: {k: v + by for k, v in d.items()}
    tips = [146.8, 153.7, 157.4, 160.5, 163.9, 166, 167.3, 167.98] if near else [146.8, 158, 165.4, 167.95]
    chord = [1, 0.8, 0.5, 0.24, 0.07, 0] if near else [1, 0.4, 0]
    thick = lambda a: np.where(np.asarray(a) / u > 146, 0.42 * np.clip((168.3 - np.asarray(a) / u) / 22, 0.1, 1) ** 0.5, 0.42)
    top = cloth(61, float(IN.y(lead)), (98, 36.5), (42.6,))

    def upper_top(a, y, c, edge):
        rgb = top(a, y, c, edge)
        # The opening over the guns.
        aft, side = (IN.y(lead) - y) / u, np.abs(a) / u
        gap = np.maximum(np.abs(aft - 20) - 11.5, side - 5.2)
        rgb = over(rgb, CREAM_DARK * 0.7, step(1.4, 0.9, gap))
        return over(rgb, DARK * 0.8, step(0.2, -0.2, gap))
    m.wing("upper", lambda a, y, h: np.stack([a, y, IN.z(UPPER - 1.5) + h], -1), 168 * u, IN.edges(shifted(front, lead), shifted(cut | back, lead)), thick,
           [v * u for v in ([0, 6, 10, 12.6, 13.8, 15.4, 42.6, 95] if near else [0, 8, 15.4, 80]) + tips], (upper_top, cloth(62, float(IN.y(lead)), (98, 36.5), (), 0.94)), 22, crease=70, gloss=25, chord=chord)
    low = lead + STAGGER
    m.wing("lower", lambda a, y, h: np.stack([a, y, IN.z(LOWER(a / u) - 1.5) + h], -1), 168 * u, IN.edges(shifted(front, low), shifted({0: 54} | back, low)), thick,
           [v * u for v in ([11.5, 60, 100] if near else [11.5, 80]) + tips], (cloth(63, float(IN.y(low)), (98, 36.5)), cloth(64, float(IN.y(low)), (98, 36.5), (), 0.94)), 22, crease=70, gloss=25, chord=chord, root=11.5 * u)

    # ---- the tail: a low, raked plane, notched for a rudder shaped like a comma
    tail_front = {0: 177.5, 41: 177.5, 43.8: 182, 46.2: 197.5, 47: 208}
    tail_back = {0: 201, 1.9: 201, 9.5: 215, 12.5: 219, 38: 219, 42.5: 217, 45.6: 213.5, 47: 208}
    m.wing("tail", lambda a, y, h: np.stack([a, y, IN.z(7.4) + h], -1), 47 * u, IN.edges(tail_front, tail_back), lambda a: 0.26 + 0 * a,
           [v * u for v in ([0, 1.9, 9.5, 12.5, 26, 38, 41, 43.8, 45.6, 46.98] if near else [0, 2, 12, 41, 46.9])],
           (cloth(67, float(IN.y(177.5)), (0, 23.5)), None), 22, crease=70, gloss=25, chord=[1, 0.6, 0.12, 0] if near else [1, 0.4, 0])
    fin_front = {-6.4: 203, 8.6: 203, 9.4: 190, 11: 181, 14.9: 178.5, 18.6: 179.5, 23.3: 183.3, 27: 190, 30.2: 203, 30.6: 208}
    fin_back = {-6.4: 209, -5.6: 213, -2.8: 218.7, 3.7: 223.5, 14.9: 225, 22.3: 224, 26.6: 220.6, 29.6: 214.9, 30.6: 208}

    def fin_paint(a, y, c, edge):
        aft, up = IN.middle - y / u, a / u - 6.4
        rgb = tone(OLIVE, y, a, 71, 0.1)
        ribs = np.abs(near_to(up, (-1, 6, 13, 20, 26)))
        rgb = over(rgb, OLIVE_PALE, 0.35 * step(1.3, 0.7, ribs) * step(202, 204, aft))
        rgb = rgb * (1 - 0.1 * np.exp(-((ribs - 2) / 0.9) ** 2))[..., None]
        rgb = seam(rgb, (aft - 203) * u, 0.09, 0.6, 0.25)
        rgb = over(rgb, BRASS * 0.8, 0.9 * step(1.1, 0.8, np.maximum(np.abs(aft - 203) - 1.5, np.abs(near_to(up, (3, 15, 26))))))
        return worn(rgb, edge, OLIVE_PALE, 73, y, a, 0.14, 0.7)
    lift = lambda d: {k + 6.4: v for k, v in d.items()}
    m.wing("fin", lambda a, y, h: np.stack([h, y, IN.z(-6.4) + a], -1), 37 * u, IN.edges(lift(fin_front), lift(fin_back)), lambda a: 0.2 * np.minimum(1, np.minimum(a / u, 37 - a / u) / 2 + 0.05),
           [v * u for v in ([0, 1, 4, 10, 15, 15.8, 17.4, 21.3, 25, 29.7, 33.4, 35.8, 36.9] if near else [0, 3.6, 15.2, 21.3, 30, 36.9])], (fin_paint, None), 22, mirror=False, chord=[1, 0.6, 0.12, 0] if near else [1, 0.4, 0])

    # ---- struts, rigging, wheels, skid and guns
    def strut(s, t):
        rgb = tone(WOOD * 1.05, 2 * s, 10 * t, 81, 0.16) * (0.82 + 0.34 * s)[..., None]
        rgb = rgb * (1 + 0.06 * np.sin(40 * s + 9 * t))[..., None]
        return over(rgb, OLIVE * 0.95, np.maximum(step(0.07, 0.055, t), step(0.93, 0.945, t)))
    m.sheet.ask("strut", (14, 120), strut)
    foot = float(LOWER(115.7)) + 0.6
    for top_, low_ in ((29, 47), (57, 75.5)):
        m.bar("strut", IN.at(low_, 115.7, foot), IN.at(top_, 115.7, UPPER - 2), (0.27, 0.13), sides=6 if near else 4, mirror=True, gloss=80)
    for top_, low_ in ((28, 26.5), (56, 60)):
        m.bar("strut", IN.at(low_, 12.6, 13), IN.at(top_, 28.3, UPPER - 2), (0.25, 0.12), sides=6 if near else 4, mirror=True, gloss=80)
    m.sheet.ask("wire", (8, 8), plain(np.array([206, 196, 172.0]), 83, 0.05))
    m.sheet.ask("leg", (10, 30), plain(OLIVE * 1.05, 85))
    axle = IN.at(37.5, 0, -45.3)
    if near:
        lines = []
        for top_, low_ in ((29, 47), (57, 75.5)):
            root_ = 26.5 if top_ == 29 else 62
            lines += [(IN.at(top_, 29, UPPER - 2), IN.at(low_, 115, foot + 0.5)), (IN.at(root_ + 14, 12.5, -13.5), IN.at(top_, 115, UPPER - 2.4))]
        lines += [(IN.at(30, 28, UPPER - 3), IN.at(60, 12.6, 14)), (IN.at(57, 28, UPPER - 3), IN.at(28, 12.6, 14)),
                  (IN.at(200, 30, 7.6), IN.at(202, 0.8, 26)), (IN.at(200, 30, 7), IN.at(202, 0.8, -3)),
                  (IN.at(29, 13, -16), axle + [-20 * u, 0, 0.2])]
        wires(m, "wire", lines)
        for x in (-1, 1):  # The horns that work the rudder.
            m.bar("leg", IN.at(203, 0, 3), IN.at(203, 5 * x, 3), (0.09, 0.05), sides=3)
    for low_ in (28.5, 61):
        m.bar("leg", IN.at(low_, 12.4, -16), axle + [21.5 * u, 0, 0], (0.2, 0.12), sides=6 if near else 4, mirror=True, gloss=70)
    m.bar("leg", axle - [27.5 * u, 0, 0], axle + [27.5 * u, 0, 0], (0.24, 0.1), sides=6 if near else 4, gloss=70)

    def wheel(s, t):
        r, a = np.hypot(2 * s - 1, 2 * t - 1), np.arctan2(2 * s - 1, 2 * t - 1)
        rgb = tone(CREAM * 0.86, 4 * s, 4 * t, 87, 0.12) * (1 - 0.05 * np.cos(a * 20) * step(0.15, 0.4, r))[..., None]
        rgb = rgb * (1 - 0.3 * step(0.68, 0.77, r))[..., None]
        rgb = over(rgb, tone(RUBBER, 5 * s, 5 * t, 88), step(0.775, 0.795, r))
        rgb = over(rgb, RUBBER * 1.6, 0.5 * np.exp(-((r - 0.9) / 0.04) ** 2))
        valve = np.hypot(2 * s - 1 - 0.42, 2 * t - 1) - 0.09
        rgb = over(rgb, CREAM_DARK * 0.7, step(0.03, 0, np.abs(valve)))
        return over(rgb, STEEL, step(0.14, 0.1, r)) * (1 - 0.45 * np.exp(-((r - 0.15) / 0.03) ** 2))[..., None]
    m.sheet.ask("wheel", (80, 80), wheel)
    rows = [(4.2, 0), (3.6, 2.0), (2.4, 10.6), (2.6, 12.2), (1.3, 13.9), (-1.3, 13.9), (-2.6, 12.2), (-2.4, 10.6), (-3.2, 0)]
    look = [0, 0.14, 0.76, 0.86, 1, 1, 0.86, 0.76, 0]
    if not near:
        rows, look = [rows[i] for i in (0, 3, 6, 8)], [look[i] for i in (0, 3, 6, 8)]
        rows[1], rows[2] = (2.0, 14.2), (-2.0, 14.2)
    m.turned("wheel", axle + [26.7 * u, 0, 0], (1, 0, 0), [(x * u, r * u) for x, r in rows[::-1]], 18 if near else 9, disc_spot(look[::-1]), 40, 40, mirror=True)
    m.bar("strut", IN.at(196, 0, -5), IN.at(208, 0, -12.6), (0.13, 0.13), gloss=60, cap=True)

    # Two machine guns under a hump, close together before the pilot.
    def gun(s, t):
        rgb = tone(np.array([66, 65, 62.0]), 2 * s, 5 * t, 91, 0.1) * (0.8 + 0.4 * s)[..., None]
        return rgb * (1 - 0.3 * (np.sin(t * 44) > 0.55) * step(0.35, 0.4, t))[..., None]
    m.sheet.ask("gun", (14, 60), gun)
    m.bar("gun", IN.at(47, 5, 24.2), IN.at(13, 5, 23.4), (0.24, 0.24), along=(1, 0, 0), sides=8 if near else 4, mirror=True, gloss=120, cap=True, spot=((0, 0), (1, 0.9)))
    if near:
        m.bar("gun", IN.at(13.2, 5, 23.4), IN.at(9.2, 5, 23.4), (0.12, 0.12), along=(1, 0, 0), sides=6, mirror=True, gloss=120, cap=True, spot=((0, 0.9), (1, 1)))
        # The padded sight between them.
        m.bar("lip", IN.at(50, 0, 25), IN.at(47, 0, 28.5), (0.12, 0.62), sides=4, cap=True, spot=((0.1, 0.1), (0.8, 0.4)))


# Share of the clip, then nose down, bank, turn, and the way aside, ahead and up. It rolls off to one side and lifts, dives with its
# guns on the mark at 0.35, shakes as they fire, then pulls up hard into a turn the other way and swings back level.
STRIKE = [(0, 0, 0, 0, 0, 0, 0), (0.13, -9, 24, 5, 0.7, -1.2, 1.2), (0.27, 17, 5, 2, 0.4, 1.6, -0.6), (0.35, 21, -1, 0, 0, 3.0, -1.7),
          (0.39, 18.5, 1.5, 0.8, 0.1, 2.5, -1.6), (0.43, 20, -2, -0.6, -0.1, 2.9, -1.7), (0.58, -13, -27, -7, -1.0, 1.7, 1.0),
          (0.74, -6, -17, -4, -0.7, 0.2, 1.1), (0.88, 2, 4, 1, 0.1, -0.3, 0.1), (1, 0, 0, 0, 0, 0, 0)]
# Hit: it rears, drops a wing, spins half round as it goes down, digs in its nose, bounces and comes to rest on a wing.
FALL = [(0, 0, 0, 0, 0, 0, 0), (0.12, -13, -9, -4, -0.4, -0.5, 0.8), (0.3, 6, 22, 14, 0.6, 0.2, -1.6), (0.5, 34, 38, 40, 1.2, 0.6, -7.5),
        (0.63, 36, 30, 62, 1.0, 0.4, -14), (0.74, 14, 13, 70, 0.6, 0, -12.6), (0.86, 9, 17, 74, 0.6, 0, -18), (1, 8, 17, 75, 0.6, 0, -18)]

if __name__ == "__main__":
    build("biplane", biplane, IN, 1, STRIKE, FALL, __doc__)
