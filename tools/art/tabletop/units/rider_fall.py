"""How a horse and its rider go down together: the falls of the mounted figures on the 3D map. `Rig` in riding.py has their joints."""
import copy

import numpy as np

import riding as R

UP = np.array([0, 0, 1.])
POLES = {'horseman': ((-.5, -.5, -1), (.55, -.5, -1)), 'cataphract': ((-.6, -.7, -1), (.8, -.5, -1)), 'rider': ((-.7, -.8, -1), (.75, -.8, -.9)),
         'cavalry': ((-.6, -.7, -1), (.8, -.5, -1)), 'cuirassier': ((-.6, -.7, -1), (.8, -.5, -1)), 'keshig': ((-.6, -.7, -1), (.8, -.5, -1))}


def norm(v):
    return np.asarray(v, float) / np.linalg.norm(v)


def late(poses, kind, joints):
    """The rig of the Cuirassier or the Keshig. `poses` is the pack that he was made from. Its horse's legs bend on one hinge only, so how far
    each joint is from the middle comes from `SIDES`."""
    rig = R.Rig(poses, False, joints)
    rig.kind, moving = kind, poses[1:180]
    for leg, sides in SIDES.items():
        i = rig.b[leg]
        rig.J |= {f'{leg}.{n}': R.joint(moving, i + k, i + k - 1 if k else 1, (x, 0, 0)) for k, (n, x) in enumerate(zip(('top', 'knee', 'fetlock'), sides))}
    return rig


SIDES = {'fl': (3.9, 3.8, 3.8), 'fr': (-3.5, -3.5, -3.5), 'hl': (3.9, 3.9, 4.), 'hr': (-3.9, -4.3, -4.5)}


# Where each hoof comes to lie, from its place on the trunk, and how far it is tipped back. Bent legs lie close to the belly: straight ones stood
# up from it to the player's eye. The Cataphract and the Knight still have the straight ones, and so have
# the falls that play when a rider faces up the screen: the Horseman's `fall-up-left` and the Cavalry's `fall-up`.
STRAIGHT = {'fl': ((0, 1.8, 3.6), 74), 'fr': ((0, 3.2, 1.4), 26), 'hl': ((0, 2.4, 2.0), 22), 'hr': ((0, -.8, 1.4), 28)}
BENT = {'fl': ((-7, -1.5, -1.5), 74), 'fr': ((-4.5, 3.2, 1.4), 40), 'hl': ((-6, 3.5, -2.0), 40), 'hr': ((-4, -.8, 1.4), 34)}
FOLDS = 'cuirassier', 'keshig'


# In the fall to his left the horse is seen from its head or its side. So its rump comes down with the rest of it: how far it pitches, which way it
# swings round, and how far it slides. Its tail hangs behind the fall, and then lies on the ground: the way each part of it points, by the ground.
TOWARD = -6, -8, 4.5
TAIL = (('tail', 'tail2', ((.2, (0, -.8, -.6)), (.45, (0, -.8, -.6)), (.66, (.2, -.74, -.62)), (.8, (.2, -.74, -.62)))),
        ('tail2', None, ((.2, (0, -.6, -.8)), (.45, (0, -.75, -.6)), (.7, (.5, -.65, -.5)), (.84, (.5, -.65, -.44)))))


def tail_end(rig, name):
    return rig.J[name] if name else rig.J['tail2'] + [0, -5, -9]


def tail_down(rig, row, t):
    """The tail as `TAIL` has it."""
    c = R.curve
    for name, end, keys in TAIL:
        row.hang(name)
        m, start = row[name], rig.J[name]
        now = m[:, :3] @ (tail_end(rig, end) - start)
        way = norm(c([(0, norm(tail_end(rig, end) - start)), *keys], t))
        row[name] = R.about(R.onto(now, way) @ m[:, :3], start, R.at(m, start))


def topple(rig, t):
    """Struck, the horse pitches on its knees and rolls over on its left side. The rider goes over with it (`fall`)."""
    c, row = R.curve, rig.row()
    side = c([(0, 0), (.18, 0), (.36, -13), (.60, -84), (.68, -78), (.78, -84), (1, -84)], t)
    low = c([(0, 0), (.14, -.2), (.34, -4.2), (.46, -6.4), (.60, -10.4), (.68, -9.8), (.78, -10.4), (1, -10.4)], t)
    low_down = rig.glass or rig.low
    dip, swing, off_side = TOWARD if low_down else (-15, 12, 3.2)
    row.horse((c([(0, 0), (.3, .3), (.60, off_side), (1, off_side)], t), c([(0, 0), (.12, .6), (.4, 2.4), (.6, 2.2), (1, 2.2)], t), low),
              (c([(0, 0), (.10, 5), (.34, dip), (.60, dip / 5), (1, 0)], t), side, c([(0, 0), (.3, 0), (.6, swing * 5 / 6), (1, swing)], t)),
              (c([(0, 0), (.12, 12), (.32, -4), (.62, 0), (1, -6)], t), 0, c([(0, 0), (.3, 5), (.60, -14), (.7, 2), (1, -1)], t)),
              (c([(0, 0), (.12, 14), (.36, -18), (.7, 10), (1, 4)], t), 0, 0), (c([(0, 0), (.3, -36), (.66, -20), (1, 0)], t), 0, c([(0, 0), (.5, 20), (1, 6)], t)))
    if low_down:
        tail_down(rig, row, t)
    fold = R.smooth(t, .04, .34)
    lie = R.smooth(t, .30, .62)
    kick = np.sin(np.clip((t - .55) / .45, 0, 1) * np.pi)
    laid = BENT if rig.low or rig.kind in FOLDS else STRAIGHT
    off = (0, 1.5, -1.5) if rig.J['fr.fetlock'][2] > rig.J['fl.fetlock'][2] + 1 else (0, .4, 1.0)  # From where it stands lifted, or from the stone.
    for leg, planted in (('fl', (0, .4, 1.0)), ('fr', off), ('hl', (0, 2.2, 0)), ('hr', (0, .8, 0))):
        end, bend = laid[leg]
        a = np.array(planted, float) * fold
        # A hoof goes with the trunk once it has left the stone.
        kicked = [0, .9 * kick * (1 if leg in ('fr', 'hl') else -1), .4 * kick]
        row.hoof(leg, a * (1 - lie) + (np.array(end) + kicked) * lie, bend * (fold * (leg == 'fl') * (1 - lie) + lie), free=lie)
    return row, side


# The Horseman's horse gives way at the front knees before it rolls. Its hooves stay where they are until then, and it falls back a little, onto its own
# stone and off the winner's: how far, toward the side it goes to and toward its tail, and when.
BACK = (-4, -5, 0), .14, .60
HOPS = {'fl': 2.5, 'fr': 2}  # How high each fore hoof is lifted as it rolls, or it would go into the stone.


def kneel(rig, t):
    """The horse goes down on its front knees with its nose to the ground and its rump still up, and then rolls over on its side."""
    c, row = R.curve, rig.row()
    side = c([(0, 0), (.22, 0), (.37, -12), (.50, -60), (.59, -86), (.66, -80), (.73, -84), (1, -84)], t)
    low = c([(0, 0), (.09, -.6), (.24, -4.3), (.37, -5.7), (.49, -8), (.59, -10.3), (.66, -9.7), (.73, -10.4), (1, -10.4)], t)
    dip, swing, off_side = TOWARD
    back = np.array(BACK[0]) * R.smooth(t, *BACK[1:])
    row.horse(back + (c([(0, 0), (.3, .3), (.59, off_side), (1, off_side)], t), c([(0, 0), (.12, .6), (.4, 2.4), (.59, 2.2), (1, 2.2)], t), low),
              (c([(0, 0), (.08, 3), (.24, -26), (.37, -23.4), (.59, dip / 5), (1, 0)], t), side, c([(0, 0), (.3, 0), (.59, swing * 5 / 6), (1, swing)], t)),
              (c([(0, 0), (.09, 8), (.24, -20), (.37, -20), (.49, -8), (.61, 0), (1, -6)], t), 0, c([(0, 0), (.3, 5), (.59, -14), (.7, 2), (1, -1)], t)),
              (c([(0, 0), (.09, 10), (.24, -2), (.37, -2), (.7, 10), (1, 4)], t), 0, 0), (c([(0, 0), (.3, -36), (.66, -20), (1, 0)], t), 0, c([(0, 0), (.5, 20), (1, 6)], t)))
    tail_down(rig, row, t)
    fold, lie, hop = R.smooth(t, .04, .24), R.smooth(t, .20, .61), R.smooth(t, .28, .54)
    kick = np.sin(np.clip((t - .55) / .45, 0, 1) * np.pi)
    # The fore hooves slide back under it, and the one that stands lifted comes down to the stone.
    up = rig.J['fr.fetlock'] - rig.J['fl.fetlock']
    near, off = np.array([0, -5, -.4]), np.array([0, -3.5, -.4])
    near, off = (near, off - up * [0, 1, 1]) if up[2] > 1 else (off + up * [0, 1, 1], off)
    for leg, planted in (('fl', near), ('fr', off), ('hl', np.array([0, 2.2, 0])), ('hr', np.array([0, .8, 0]))):
        end, bend = BENT[leg]
        kicked = [0, .9 * kick * (1 if leg in ('fr', 'hl') else -1), .4 * kick]
        lift = UP * HOPS.get(leg, 0) * 4 * hop * (1 - hop)
        row.hoof(leg, planted * fold * (1 - lie) + (np.array(end) + kicked) * lie + lift, (55 if leg[0] == 'f' else 0) * fold * (1 - lie) + bend * lie, free=lie)
    return row, side


# One fall for the riders. Times are shares of the clip. With these keys he lies still from .64, the last row before the page lets the fallen sink (.66).
# Found by a search on the Horseman, the Cataphract and the Knight together, against the horse as it falls. After any change check every rider against the horse, the ground and
# themselves, in half rows too and at every level of detail (docs/learnings/2026-12/29-3d-a-rider-goes-over-with-his-horse.md).
FALLEN = {
    # His hips, from where he sat. The last two have no height: how high he lies is in LYING.
    'path': ((0, (0, 0, 0)), (.12, (0, .1, -.3)), (.22, (-1.4, 1.4, -.9)), (.32, (-3.8, 4.9, -2.6)), (.41, (-8.7, 7.1, -6.6)), (.5, (-14.7, 7.8, -14.1)), (.58, (-18.3, 8.3)), (.64, (-21.4, 9.6))),
    # His hips turn, in degrees, and the rest of him on them.
    'turn': ((0, (0, 0, 0)), (.12, (3, 0, 0)), (.22, (-6.2, -7.8, 5.1)), (.32, (-20.8, -18.7, 17.2)), (.41, (-39.3, -43.1, 7.1)), (.5, (-65.2, -40.7, -6.3)), (.58, (-79.4, -13.8, 5.2)), (.64, (-65, 16.8, 29.9))),
    'chest': ((0, (0, 0, 0)), (.12, (-5, 0, 0)), (.24, (-5.9, -8.9, 1.5)), (.35, (-7.5, -3.4, 2.6)), (.47, (-.1, 4.5, 2.6)), (.58, (4, -4.4, 3.5)), (.64, (-14, -6.5, -2.8))),
    'head': ((0, (0, 0, 0)), (.12, (6, 0, 0)), (.24, (-5.2, -.5, .5)), (.35, (11, 1.5, 2.2)), (.47, (18.4, 4.8, 9.9)), (.58, (12.9, 8.5, 17.3)), (.64, (8.1, 8.4, 16.9))),
    # His legs part to let the horse out from between them.
    'l.thigh': ((0, (0, 0, 0)), (.12, (2, 0, 0)), (.24, (-.1, -9.5, 4.5)), (.35, (32.2, -16.8, -23.8)), (.47, (-8.1, -40, -24.6)), (.58, (-45.4, 23.4, -23.5)), (.64, (-18.2, 23.4, -26.3))),
    'r.thigh': ((0, (0, 0, 0)), (.12, (2, 0, 0)), (.24, (3.2, 5.2, 3.3)), (.35, (-10.4, 20.2, 5.9)), (.47, (-10.4, 16.1, 6)), (.58, (-28.1, 3.6, 1.1)), (.64, (-35.7, 15.9, 1.1))),
    'l.calf': ((0, 0), (.2, 1.8), (.37, -29.9), (.51, -41.6), (.64, -34.9)),
    'r.calf': ((0, 0), (.2, 9.1), (.37, -7.1), (.51, -5.8), (.64, 29)),
    # More for a thigh with no knee below it (the Knight's).
    'l.stiff': ((0, (0, 0, 0)), (.12, (0, 0, 0)), (.24, (-5, 0, -2.3)), (.35, (-18.4, -3.3, -39.8)), (.47, (14.8, 8.1, -39.8)), (.58, (10.2, 30.4, -45.8)), (.64, (8.1, 26.1, -23.3))),
    'r.stiff': ((0, (0, 0, 0)), (.12, (0, 0, 0)), (.24, (10.7, 7.3, -.4)), (.35, (-1.5, 5.7, -18.9)), (.47, (-.4, 17.3, -3.2)), (.58, (4, 11, -3.9)), (.64, (-.5, 8.4, 10.5))),
    # His right hand from its standing place, by the chest; where the weapon in it points; and how far it is turned about itself.
    'r.hand': ((0, (0, 0, 0)), (.12, (-.8, .1, 1.2)), (.24, (-3.1, 1.9, 1.5)), (.36, (-1.6, .6, 2.3)), (.46, (-.2, -1.9, 0)), (.56, (.8, -1.7, -.7)), (.64, (2.1, -2.3, -1.5))),
    'way': ((0, (0, 0, 1)), (.14, (.09, .02, .97)), (.24, (.13, -.21, .94)), (.36, (-.54, .55, .72)), (.46, (-.11, .74, -.03)), (.56, (.03, 1.1, -.04)), (.64, (.15, .93, .01))),
    'roll': ((0, 0), (.24, 13.9), (.42, -.2), (.56, -34.2), (.64, -32.8)),
    # The left hand leaves the reins and goes out to break the fall.
    'l.hand': ((0, (0, 0, 0)), (.12, (3.6, 2.3, 7.3)), (.22, (2.2, .6, 1.9)), (.32, (3.6, 1.1, 3.3)), (.42, (4.4, .5, 7.2)), (.5, (3.1, .2, 7.8)), (.58, (4.6, -.7, 6.5)), (.64, (6.6, -1.9, 5.8))),
    # Where the elbows point, by the chest, once they have left their place in POLES.
    'r.elbow': ((.24, (-.81, -.51, -.72)), (.44, (-1.01, -.32, -.75)), (.64, (-.77, -.48, -.76))),
    'l.elbow': ((.31, (1.22, -.02, -1.13)), (.47, (1.01, -.74, -.35)), (.64, (.79, -.28, .45))),
}
# With the horse that kneels, for the fall to his left, so in the glass (`fall_left`): his chest lands first, and then his arms and legs, which end limp and close to him.
# He lies near the horse, or the word "Destroyed" covers him when he faces W. Found from FALLEN; check it in the same way.
# His arms and legs settle later than there, until .76, as he begins to fade.
LIMP = {
    'path': ((0, (0, 0, 0)), (.12, (0, .1, -.3)), (.22, (-1.4, 1.4, -.9)), (.32, (-3.8, 4.9, -2.6)), (.41, (-8.7, 7.1, -6.6)), (.4775, (-11.7, 7.8, -14.1)), (.55, (-14.3, 8.3)), (.61, (-15.4, 9.6))),
    'turn': ((0, (0, 0, 0)), (.12, (3, 0, 0)), (.22, (-6.2, -7.8, 5.1)), (.32, (-20.8, -18.7, 17.2)), (.41, (-39.3, -43.1, 7.1)), (.4775, (-65.2, -40.7, -6.3)), (.55, (-79.4, -13.8, 5.2)), (.61, (-65, 16.8, 29.9))),
    'chest': ((0, (0, 0, 0)), (.12, (-5, 0, 0)), (.24, (-5.9, -8.9, 1.5)), (.35, (-7.5, -3.4, 2.6)), (.455, (-.1, 4.5, 2.6)), (.55, (4, -4.4, 3.5)), (.61, (-14, -6.5, -2.8))),
    'head': ((0, (0, 0, 0)), (.12, (6, 0, 0)), (.24, (-5.2, -.5, .5)), (.35, (11, 1.5, 2.2)), (.47, (18.4, 4.8, 9.9)), (.652, (12.9, 8.5, 17.3)), (.73, (8.1, 8.4, 16.9))),
    'l.thigh': ((0, (0, 0, 0)), (.12, (2, 0, 0)), (.24, (-.1, -9.5, 4.5)), (.35, (32.2, -16.8, -23.8)), (.47, (-8.1, -40, -24.6)), (.652, (-28.46, 31.31, -28.925)), (.695, (0, 46, -39)), (.76, (3, 46, -39))),
    'r.thigh': ((0, (0, 0, 0)), (.12, (2, 0, 0)), (.24, (3.2, 5.2, 3.3)), (.35, (-10.4, 20.2, 5.9)), (.47, (-10.4, 16.1, 6)), (.652, (-24.565, -8.16, -6.985)), (.695, (-21, -30, -22)), (.76, (-18, -30, -22))),
    'l.calf': ((0, 0), (.2, 1.8), (.37, -29.9), (.519, -49.09), (.73, -63)),
    'r.calf': ((0, 0), (.2, 9.1), (.37, -7.1), (.519, -5.17), (.73, -4)),
    'r.hand': ((0, (0, 0, 0)), (.12, (-.8, .1, 1.2)), (.24, (-3.1, 1.9, 1.5)), (.36, (-1.6, .6, 2.3)), (.46, (-.2, -1.9, 0)), (.614, (1.92, -1.455, -2.205)), (.73, (4, -1, -5))),
    'way': ((0, (0, 0, 1)), (.14, (.09, .02, .97)), (.24, (.13, -.21, .94)), (.36, (-.54, .55, .72)), (.46, (-.11, .74, -.03)), (.614, (.03, 1.1, -.04)), (.73, (.15, .93, .01))),
    'roll': ((0, 0), (.24, 13.9), (.42, -.2), (.614, -34.2), (.73, -32.8)),
    'l.hand': ((0, (0, 0, 0)), (.12, (3.6, 2.3, 7.3)), (.22, (2.2, .6, 1.9)), (.32, (3.6, 1.1, 3.3)), (.42, (4.4, .5, 7.2)), (.5, (3.1, .2, 7.8)), (.652, (4.915, -1.505, 5.275)), (.73, (5.5, -3, 3))),
    'r.elbow': ((.24, (-.81, -.51, -.72)), (.44, (-.926, -.376, -.754)), (.73, (-.77, -.48, -.76))),
    'l.elbow': ((.31, (1.22, -.02, -1.13)), (.47, (1.006, -.691, -.122)), (.73, (1, -.6, .3))),
}
# ACROSS begins
# For when he faces up the screen (`fall-up`): to the same side, but he comes down flat on that side, his legs together, straight out from his horse. With
# FALLEN his length runs up the screen there, and he seems to stand or to crouch. The first keys are the same. Found and checked as FALLEN was, on the Cavalry.
ACROSS = {
    'path': ((0, (0, 0, 0)), (.12, (0, .1, -.3)), (.22, (-1.4, 1.4, -.9)), (.32, (-3.8, 4.9, -2.6)), (.41, (-12.01, 5.8, -6.77)), (.5, (-20.45, 5.06, -12.19)), (.58, (-22.84, 4.63, -21.28)), (.64, (-24.31, 7.73, -23.82))),
    'turn': ((0, (0, 0, 0)), (.12, (3, 0, 0)), (.22, (-6.2, -7.8, 5.1)), (.32, (-20.8, -18.7, 17.2)), (.41, (-19.38, -38.08, 8.18)), (.5, (-34.48, -73.03, 13.81)), (.58, (-59.78, -81.03, 52.28)), (.64, (-40.86, -93.84, 37.48))),
    'chest': ((0, (0, 0, 0)), (.12, (-5, 0, 0)), (.24, (-5.9, -8.9, 1.5)), (.35, (-7.5, -3.4, 2.6)), (.41, (-4.93, -2.83, 4.89)), (.5, (-1.25, -2.01, 8.17)), (.58, (1.66, -1.36, 10.76)), (.64, (2.91, -1.08, 11.87))),
    'head': ((0, (0, 0, 0)), (.12, (6, 0, 0)), (.24, (-5.2, -.5, .5)), (.35, (11, 1.5, 2.2)), (.41, (7.25, 1.07, 1.56)), (.5, (1.89, .46, .64)), (.58, (-2.34, -.02, -.09)), (.64, (-4.16, -.23, -.4))),
    'l.thigh': ((0, (0, 0, 0)), (.12, (2, 0, 0)), (.24, (-.1, -9.5, 4.5)), (.35, (32.2, -16.8, -23.8)), (.41, (16.13, -45.64, -22.88)), (.5, (8.46, 19.75, 49.15)), (.58, (-20.81, 91.3, 39.87)), (.64, (-19.92, 56, 59.86))),
    'r.thigh': ((0, (0, 0, 0)), (.12, (2, 0, 0)), (.24, (3.2, 5.2, 3.3)), (.35, (-10.4, 20.2, 5.9)), (.41, (-3.47, 16.68, -.2)), (.5, (-7.94, -15.67, -39.39)), (.58, (-12.42, -62.35, -32.94)), (.64, (-20.65, -20.98, -42.18))),
    'l.calf': ((0, 0), (.2, 1.8), (.37, -29.9), (.41, -56.16), (.5, -28.06), (.58, -12.01), (.64, -4.68)),
    'r.calf': ((0, 0), (.2, 9.1), (.37, -7.1), (.41, -2.43), (.5, -28.23), (.58, -28.3), (.64, -43.13)),
    'r.hand': ((0, (0, 0, 0)), (.12, (-.8, .1, 1.2)), (.24, (-3.1, 1.9, 1.5)), (.36, (-1.6, .6, 2.3)), (.41, (2.33, 2.68, 1.7)), (.5, (8.06, 4.42, -1.15)), (.58, (13.83, 3.28, -1.29)), (.64, (15.06, 4.3, -1.8))),
    'way': ((0, (0, 0, 1)), (.14, (.09, .02, .97)), (.24, (.13, -.21, .94)), (.36, (-.54, .55, .72)), (.41, (-.15, .54, .7)), (.5, (0, 1.08, .3)), (.58, (.09, 1.07, .09)), (.64, (.14, .99, 0))),
    'roll': ((0, 0), (.24, 13.9), (.41, -14.29), (.5, -26.24), (.58, -43.52), (.64, -32.8)),
    'l.hand': ((0, (0, 0, 0)), (.12, (3.6, 2.3, 7.3)), (.22, (2.2, .6, 1.9)), (.32, (3.6, 1.1, 3.3)), (.41, (4.38, .74, 5.98)), (.5, (4.75, .27, 7.32)), (.58, (6.15, -3.58, 10.7)), (.64, (4.99, -2.26, 9.21))),
    'r.elbow': ((.24, (-.81, -.51, -.72)), (.41, (-1.16, -.39, -.58)), (.5, (-1.14, -.55, -1.02)), (.58, (-1.45, -.53, -.05)), (.64, (-1.48, -.45, .22))),
    'l.elbow': ((.31, (1.22, -.02, -1.13)), (.41, (-.07, .44, -.37)), (.5, (-1.01, .06, .32)), (.58, (-1.1, -.08, .84)), (.64, (-1.38, .06, 1))),
}
# ACROSS ends
STAYS = .36, .54  # When he stops going down with the saddle, for the kneeling horse takes it lower than FALLEN has it.
SLACK = 0, .16  # When he drops the reins: at once, for his hand flies up, and would draw them out.
FREE = .07, .36  # When he comes out of the saddle.
LYING = 7.88, 1.67  # How high above the ground his hips and his weapon come to lie.
BOOTED = {'cavalry': .25}  # How much higher that is in heavy boots.
DROPPED = {'cataphract': ((-22.4, -13.2), -4.8, -2.1, .17)}  # A lance too long to go down with him: where its grip lands, its heading and its roll, and when he lets go.
CREST = -.25, .4, -1.5  # Where the Horseman's left hand leaves the reins on the horse's neck, from its standing place.

BROUGHT = {'cavalry': (-10.9, -.6, 35.9), 'cuirassier': (-9.2, .6, 36.2)}  # Where a weapon held far out is brought in to as he tips, or the arm would not reach.
ROLLED = {'cavalry': -41}  # How much more a curved blade is turned about itself, to lie flat.
FLUNG = {'cuirassier': (.17, (-32.5, 17, 2.4), 20, 0)}  # A weapon that flies on from his hand: when he lets go, where its grip lands, its heading and its roll.
NEARER = {'cavalry': (2.5, -3, 0)}  # How much nearer the horse he comes to lie in the falls to his right, or the word "Destroyed" covers him when he faces E.
CLEARS = {'cavalry': (0, 7, -12)}  # How much more the thigh next to the kneeling horse turns, or the calf goes into the horse as he lands.
PADDED = {'keshig': (1, (-14, 0, 10))}  # For a long quilted coat: how much higher he goes, and how much more his left thigh turns as it clears the horse.


def fall(rig, t):
    """The rider goes over with his horse. He keeps his seat as it tips to its right, comes off that side shoulder first with his legs
    behind him, and lies on his face beside it."""
    row, _ = (kneel if rig.kneels else topple)(rig, t)
    seat, g, legs = rig.J['hips'], rig.J['grip'], 'l.calf' in rig.b
    right, left = rig.poles if rig.glass else POLES[rig.kind]
    sits = {'r.elbow': ((0, right),), 'l.elbow': ((0, left), (.14, left))}
    ground = LYING[0] + BOOTED.get(rig.kind, 0) - seat[2]
    table = LIMP if rig.kneels else ACROSS if rig.across else FALLEN
    now = {k: R.curve([(at, (*v, ground) if k == 'path' and len(v) == 2 else v) for at, v in sits.get(k, ()) + keys], t) for k, keys in table.items()}
    if rig.kind in PADDED:
        higher, more = PADDED[rig.kind]
        now['path'] = now['path'] + UP * higher * R.smooth(t, .2, .36)
        now['l.thigh'] = now['l.thigh'] + np.array(more) * R.curve([(.24, 0), (.35, 1), (.47, 0)], t)
    if rig.kind in NEARER and not (rig.glass or rig.across):
        now['path'] = now['path'] + np.array(NEARER[rig.kind]) * R.smooth(t, .4, .6)
    if rig.kneels:
        now['l.thigh'] = now['l.thigh'] + np.array(CLEARS.get(rig.kind, (0, 0, 0))) * R.curve([(.44, 0), (.57, 1), (.68, 0)], t)
        low = copy.copy(rig)
        low.low, stays = True, 1 - R.smooth(t, *STAYS)
        lower = R.at(row['barrel'], seat) - R.at(topple(low, t)[0]['barrel'], seat)
        now['path'] = now['path'] + lower * stays + np.array(BACK[0]) * R.smooth(t, *BACK[1:]) * (1 - stays)
    saddle, away = R.hung(row['barrel'], (0, 0, 0), seat), R.about(R.turned(np.radians(now['turn'])), seat, seat + now['path'])
    row['hips'] = R.between(saddle, away, R.smooth(t, *FREE), seat)
    row.hang('chest', now['chest'])
    row.hang('head', now['head'])
    row.hang('cloak', (R.curve([(0, 0), (.3, -26), (.5, -30), (.64, 0)], t), 0, 0))
    for s in 'lr':
        row.hang(f'{s}.thigh', now[f'{s}.thigh'] + (0 if legs else now[f'{s}.stiff']))
        row.hang(f'{s}.calf', (now[f'{s}.calf'], 0, 0))
    if rig.arms:
        return rig.arms(row, t)
    chest = row['chest']
    if rig.glass:
        now['l.hand'] = now['l.hand'] + rig.brought + rig.higher * R.smooth(t, .36, .56)
    elif rig.kind in BROUGHT:
        now['r.hand'] = now['r.hand'] + (np.array(BROUGHT[rig.kind], float) - g) * R.smooth(t, 0, .2)
    hand, way = R.at(chest, g + now['r.hand']), norm(now['way'])
    aim = R.turned(way * np.radians(now['roll'] + ROLLED.get(rig.kind, 0))) @ R.onto(rig.J['axis'], way)
    held = chest[:, :3] @ R.part_way(chest[:, :3].T @ aim, R.smooth(t, .14, .34))
    dropped = None if rig.glass else DROPPED.get(rig.kind)
    if not dropped:  # His fist stays shut on the weapon, which comes down flat on the ground under it.
        lie = R.smooth(t, .46, .62)
        hand[2] = hand[2] * (1 - lie) + LYING[1] * lie
    row['weapon'] = R.about(held, g, hand)
    if 'r.hand' in rig.b:
        row.right(chest[:, :3] @ now['r.elbow'])
    else:  # The Knight's fist is one with his lance.
        row.arm('r', chest[:, :3] @ now['r.elbow'])
    if dropped:
        (x, y), heading, roll, gone = dropped
        way = np.array([np.sin(np.radians(heading)), np.cos(np.radians(heading)), 0])
        flat = R.turned(way * np.radians(roll)) @ R.onto(rig.J['axis'], way)
        s, down = R.smooth(t, gone, .62), np.clip((t - gone) / (.62 - gone), 0, 1) ** 2
        place = np.append((hand * (1 - s) + np.array([x, y, 0]) * s)[:2], hand[2] * (1 - down) + LYING[1] * down)
        row['weapon'] = R.about(held @ R.part_way(held.T @ flat, s), g, place)
    if not rig.glass and rig.kind in FLUNG and t > FLUNG[rig.kind][0]:  # It leaves as fast as his hand goes, and falls as things do.
        gone, land, heading, roll = FLUNG[rig.kind]
        before, last = fall(rig, gone - .01)[rig.b['weapon']], fall(rig, gone)[rig.b['weapon']]
        row['weapon'] = thrown(before, last, g, rig.J['axis'], (t - gone) / (.62 - gone), .01 / (.62 - gone), land, heading, roll)
    row.left(R.at(chest, rig.J['l.grip'] + now['l.hand']), chest[:, :3] @ now['l.elbow'])
    if 'faces' in rig.J:  # The shield turns to lie flat.
        m, end = row['l.fore'], rig.J['l.fore']
        way = norm(m[:, :3] @ (rig.J['l.grip'] - end))
        face, up = (norm(v - way * (way @ v)) for v in (m[:, :3] @ rig.J['faces'], UP))
        angle = np.arctan2(way @ np.cross(face, up), face @ up)
        row['l.fore'] = R.about(R.turned(way * angle * R.smooth(t, .3, .62)) @ m[:, :3], end, R.at(m, end))
    drop = R.smooth(t, *SLACK)
    row.reins(drop)
    if rig.kind == 'horseman':  # They come to rest on the crest of its neck.
        hand, crest = R.at(row['l.fore'], rig.J['l.grip']), R.at(row['neck'], rig.J['l.grip'] + CREST)
        row['reins'] = R.about(row['neck'][:, :3], rig.J['l.grip'], hand * (1 - drop) + crest * drop)
    return row.m


def fall_low(rig, t):
    """The same fall, to the same side, with a horse that comes down as low as in the fall to his left: legs bent, rump and tail down."""
    low = copy.copy(rig)
    low.low = True
    return fall(low, t)


def fall_across(rig, t):
    """To the same side, but he lies flat and straight out from his horse. Facing up the screen he lies across it then, and plainly lies."""
    out = copy.copy(rig)
    out.across = True
    return fall(out, t)


# --- The fall to his left

# In the glass his sword hand is the one that breaks the fall. So he starts as in the other fall and lets go early, and what he held drops on
# the far side of the horse: when, where its grip lands, its heading, and how much higher than the other hand his own comes down.
LET_GO = {'cavalry': (.19, (-25, 21, 2.4), 38, 4), 'cuirassier': (.17, (-25, 21, 2.4), 40, 4)}
# Or he takes it over with him, lets go as he comes down, and it lies with its end by that hand: when his hand starts across and how much higher
# it comes down; how his fist tilts to lift the butt over the horse's neck, and when; when he lets go and it is down, where its grip lies, its heading.
KEEPS = {'horseman': (.14, 4, (3, 30.1, 10.8), (.262, .371, .41, .597), (.48, .577), (29.3, 13.8, 1.67), 92)}
SWAPS = .25  # How long his hand takes from where it starts to where it breaks the fall.
GLASS = np.array([-1., 1, 1])


def across(name):
    """The bone or joint in the same place on the other side."""
    head, dot, tail = name.partition('.')
    return {'l': 'r', 'r': 'l', 'fl': 'fr', 'fr': 'fl', 'hl': 'hr', 'hr': 'hl'}.get(head, head) + dot + tail


def in_the_glass(rig):
    """The same horse and rider as a mirror shows them. What he holds is not in it."""
    own, seen = rig.J, copy.copy(rig)
    seen.J = {across(k): v * GLASS for k, v in own.items() if k not in ('grip', 'axis', 'l.grip', 'r.hand', 'l.axis', 'faces')}
    seen.J |= {'grip': own['l.grip'] * GLASS, 'r.hand': own['l.grip'] * GLASS, 'l.grip': own['r.hand'] * GLASS, 'axis': UP}
    seen.b = {k: i for k, i in rig.b.items() if k != 'r.hand'}
    seen.poles = [np.array(p) * GLASS for p in POLES[rig.kind][::-1]]
    seen.brought = own['l.grip'] - seen.J['l.grip']  # From where he held his weapon to where the other hand was.
    seen.higher = UP * (KEEPS[rig.kind][1] if rig.kind in KEEPS else LET_GO.get(rig.kind, (0, 0, 0, 0))[3])
    seen.glass, seen.arms = True, None
    return seen


def fall_left(rig, t):
    """The same fall to the other side, for when that is the side the player sees: worked out in the glass, and turned back."""
    seen = in_the_glass(rig)
    row, there = rig.row(), fall(seen, t)
    for name, i in rig.b.items():
        if across(name) in seen.b:
            j = seen.b[across(name)]
            for k in range(3 if name in R.LEGS else 1):
                row.m[i + k] = there[j + k] * GLASS[:, None] * np.append(GLASS, 1)
    if rig.arms:
        return rig.arms(row, t)
    row.reins(R.smooth(t, *SLACK))
    if rig.kind in KEEPS:
        starts, _, tilt, (up, held_up, down, level), (gone, lands), land, heading = KEEPS[rig.kind]
    else:
        gone, land, heading, _ = LET_GO[rig.kind]
        starts, lands, tilt = gone, .62, None
    shoulder, elbow, wrist, chest = rig.J['r.upper'], rig.J['r.fore'], rig.J['r.hand'], row['chest']
    first, over = fall(rig, t), R.smooth(t, starts, starts + SWAPS)
    whole = lambda m: np.vstack([m, [0, 0, 0, 1]])  # noqa: E731
    held = chest @ np.linalg.inv(whole(first[rig.b['chest']])) @ whole(first[rig.b['r.hand']])  # By his chest, as the other fall has it.
    out = chest[:, :3] @ POLES[rig.kind][0] * (1 - over) + (R.at(row['r.fore'], elbow) - R.at(row['r.upper'], shoulder)) * over
    row['weapon'] = R.between(held, R.about(row['r.fore'][:, :3], wrist, R.at(row['r.fore'], wrist)), over, wrist)
    if tilt:
        turn = R.turned(np.radians(tilt) * R.smooth(t, up, held_up) * (1 - R.smooth(t, down, level)))
        row['weapon'] = R.about(turn @ row['weapon'][:, :3], wrist, R.at(row['weapon'], wrist))
    row.right(out)
    if t > gone:  # As in `fall`: it leaves as fast as his hand goes.
        before, last = fall_left(rig, gone - .01)[rig.b['weapon']], fall_left(rig, gone)[rig.b['weapon']]
        row['weapon'] = thrown(before, last, rig.J['grip'], rig.J['axis'], (t - gone) / (lands - gone), .01 / (lands - gone), land, heading, 0)
    return row.m


def fall_left_kneeling(rig, t):
    """The fall with the horse that kneels first (`kneel`), to his left."""
    kneels = copy.copy(rig)
    kneels.kneels = True
    return fall_left(kneels, t)


def thrown(before, last, grip, axis, s, step, land, heading, roll):
    """A weapon on its way from his hand to the ground, at a share of that time. `before` is where it was a `step` before `last`."""
    s, start = min(s, 1), R.at(last, grip)
    pace = (start - R.at(before, grip)) / step
    way = np.array([np.sin(np.radians(heading)), np.cos(np.radians(heading)), 0])
    flat = R.turned(way * np.radians(roll)) @ R.onto(axis, way)
    return R.about(last[:, :3] @ R.part_way(last[:, :3].T @ flat, R.smooth(s)), grip, start + pace * s + (np.array(land) - start - pace) * s ** 2)
