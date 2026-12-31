"""Repose the War Elephant and Chariot Archer after building their packs (#4436).

    python3 tools/art/tabletop/rests/beasts.py
    python3 tools/art/tabletop/rests/beasts.py --verify

Run after either Blender builder. Both packs must be present. Keep the existing
walk and strike contact rows, then make the resting poses and transitions.

References for the waiting team and the seated driver with his goad:
British Museum, Parthenon north frieze, figure 73 (Room 18 large print guide).
https://www.britishmuseum.org/sites/default/files/2020-12/Room_18_Parthenon_Large_Print_Guide.pdf#page=21
A decorated elephant with a howdah on its back (painting, Wikimedia Commons).
https://commons.wikimedia.org/wiki/File:A_decorated_elephant_with_a_howdah_on_its_back.jpg
"""

import argparse
import hashlib
import json
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

HERE = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(HERE), str(HERE.parent / "war-elephant")]
import chariot as c  # noqa: E402
import idle  # noqa: E402
import moves as e  # noqa: E402


def elephant(row, amount=1.0, phase=None, planted=1.0):
    """Uncurl from the root out, keeping each section attached to its moving parent."""
    out = row.copy()
    parent = np.eye(4)
    for bone, degrees in zip((17, 18, 19), (54, 87, 47)):
        joint = e.at(row[bone], e.JOINTS[e.BONES[bone]])
        parent = e.hung(parent, joint, [("x", degrees * amount)])
        out[bone] = parent[:3] @ c.whole(row[bone])
    # Each weapon shares its hand bone. Move the grip, then solve back to the shoulder.
    for who, bone, degrees, drop in (("mahout", 26, 43, 0.7), ("warrior", 34, 17, 1.6)):
        a = e.ARMS[who]["right"]
        hand = e.hung(
            c.whole(row[bone]),
            a["hand"],
            [("x", degrees * amount), ("y", (11 if who == "warrior" else 0) * amount)],
            (0, 0, -drop * amount),
        )
        arms = {}
        # Project out the distance along the old arm. Otherwise a straight elbow can flip.
        pole = row[bone - 2, :, :3] @ (a["joints"][1] - a["joints"][0])
        axis = e.unit(e.at(row[bone], a["joints"][2]) - e.at(row[bone - 2], a["joints"][0]))
        pole -= axis * (axis @ pole)
        hand = e.arm(arms, who, "right", c.whole(row[bone - 4]), hand, pole)
        out[bone - 2 : bone + 1] = [arms[who + ".right.upper"][:3], arms[who + ".right.fore"][:3], hand[:3]]
    for name, shift in (("fore.left", -1.9), ("hind.left", 1.1)):
        weight, lift = (planted, 0) if phase is None else step(phase / 2 if name.startswith("fore") else (phase - 2) / 5)
        if not weight:
            continue
        j = e.BONES.index(name + ".upper")
        foot = e.hung(c.whole(row[j + 2]), np.zeros(3), shift=(0, shift * weight, lift))
        rest = np.array(e.LEGS[name])
        hip, ankle = e.at(row[1], rest[0]), e.at(foot, rest[2])
        pole = row[j, :, :3] @ (rest[1] - rest[0])
        along = e.unit(e.at(row[j + 2], rest[2]) - hip)
        pole = pole - along * (along @ pole)
        knee, end = e.bend(hip, ankle, *np.linalg.norm(np.diff(rest, axis=0), axis=1), pole)
        out[j : j + 3] = [m[:3] for m in (*e.chained(rest, [hip, knee, end]), foot)]
    return out


BUILT = c.archer(c.BUILT)
INVERSE = {k: np.linalg.inv(m) for k, m in BUILT.items()}


def carry(row, aim=90, amount=1.0, sway=(0, 0, 0), low=0.0, loose=1.0):
    # The next arrow rests in the right hand, clear of the string.
    opts = dict(
        aim=aim,
        chest=aim + 68 - 34 * amount,
        drawn=1 - amount,
        near=2.4 * amount - 1.6 * loose,
        flip=-38 * loose - 9 * (1 - loose) * amount,
        low=np.radians(20 * amount + low + 34 * loose),
        sway=sway,
        head=aim + 8 - 42 * amount,
    )
    f = c.archer(**opts)
    if loose:
        # Lift the nock over the bow hand when the two hands meet.
        nock = f["arrow"][:3, 3]
        hand = nock + np.array([1.2, -3.8, -0.7 + 3.6 * (1 - loose)]) * loose
        way = c.unit(f["arrow"][:3, 1] * (1 - loose) + np.array([-0.72, -0.16, -0.67]) * loose)
        f = c.archer(**opts, hand=hand, arrow=(hand + way * 0.22, way))
    for name, m in f.items():
        row[c.B[name]] = row[1] @ m @ INVERSE[name]


def step(t):
    """Lift, travel and settle. The sole never moves sideways while planted."""
    u = c.smooth(t)
    return 1 - u, 3.2 * u * (1 - u)


def war_elephant(clips):
    # Keep the pack’s walk. Rebuild only the trunk and the two weapon arms from the original rig.
    moving = [17, 18, 19, 24, 25, 26, 32, 33, 34]
    for i, row in enumerate(e.march(len(clips["march"]))):
        clips["march"][i, moving] = elephant(row, planted=0)[moving]
    strike = clips["strike"]
    for i, row in enumerate(e.strike(len(strike), 0.35)):
        t = i / (len(strike) - 1)
        if 0.28 <= t <= 0.45:
            continue
        # The left forefoot comes down before the right stamps. The left hind foot
        # steps back during the stamp. On recovery they settle in reverse.
        phase = i if t < 0.28 else (len(strike) - 1 - i) * 0.65
        amount = 1 - c.smooth(phase / 7.5)
        if phase < 8:
            strike[i] = elephant(row, amount, phase)
    fall = clips["fall"]
    # Hold the supporting feet until the roll takes the weight off them.
    for i, row in enumerate(e.fall(len(fall))[:9]):
        fall[i] = elephant(row, 1 - c.smooth(i / 9), planted=1 - c.smooth((i - 6) / 3))
    return elephant(e.still())


def team(row, phase=0, idle=None, fall=0):
    """The diagonal pairs step in turn. The driver, bits and reins keep their existing weights."""
    for side, offset, nod, late in (("left", 2.8, -5, 0), ("right", 2.0, 2, 0.15)):
        horse = c.Horse(side, None)
        horse.crown = np.array([horse.x, 17.0, 26.0])
        amount, lift = step(phase / 0.5)
        lifts = {"hind_l": ((0, offset * amount, lift), 0)}
        for leg, distance, start in (("fore_l", 0.86, 0.5), ("fore_r", -0.45, 0), ("hind_r", 0.8, 0.5)):
            weight, up = step((phase - start) / 0.5)
            lifts[leg] = ((0, distance * weight, up * 0.65), 0)
        neck, head, plume = (nod * (1 - c.smooth(phase)), 0), (0, 0), (0, 0)
        if idle is not None:

            def wave(n):
                return c.wave(idle - late, n)

            neck = (nod + 2.5 * wave(1), 2 * wave(1))
            head, plume = (2 * wave(2), 3 * wave(1)), (4 * wave(2), 3 * wave(1))
        if side == "left":
            head = (head[0] - 7 * (1 - c.smooth(phase)), head[1])
        if fall:
            kick = c.pulse(fall, 0.05, 0.35, 0.95)
            limp = c.smooth(fall / 0.7)
            neck = (neck[0] + 9 * kick - 7 * limp, 0)
            head, plume = (head[0] - 8 * limp, 0), (-8 * kick, 0)
            lifts["hind_l"] = ((0, offset * amount - kick, kick + 0.5 * limp), -20 * kick)
            for leg, (y, z, pitch) in {
                "fore_l": (1.2 * kick, 2.6 * kick + 0.8 * limp, -40 * kick - 22 * limp),
                "fore_r": (0.6 * kick, 1.6 * kick + 1.6 * limp, -30 * kick - 30 * limp),
                "hind_r": (0.8 * limp, 1.3 * kick + 0.9 * limp, -26 * limp),
            }.items():
                lifts[leg] = ((0, lifts[leg][0][1] + y, z), pitch)
        poses = horse.pose(neck=neck, head=head, plume=plume, lifts=lifts)
        for bone in (*c.HORSE_BONES[5:], "neck", "head", "plume"):
            name = bone + "." + side
            row[c.B[name]] = row[1] @ poses[name]


def drop(rows):
    """Let go of the low bow and arrow. Roll each about its own centre onto its old landing spot."""
    for name, centre in (("bow", (0, 0, 0)), ("arrow", (0, c.ARROW / 2, 0))):
        start = c.whole(rows[0, c.B[name]]) @ BUILT[name]
        end = c.whole(rows[10, c.B[name]]) @ BUILT[name]
        r = end[:3, :3] @ start[:3, :3].T
        axis = np.array([r[2, 1] - r[1, 2], r[0, 2] - r[2, 0], r[1, 0] - r[0, 1]])
        angle = np.arccos(np.clip((np.trace(r) - 1) / 2, -1, 1))
        a, b = c.at(start, centre), c.at(end, centre)
        for i in range(1, 10):
            t = i / 10
            k = c.smooth(t)
            m = c.whole(c.about(axis, angle * k, a)) @ start
            m[:3, 3] += (b - a) * [k, k, t * t]
            if name == "bow":
                m[0, 3] -= 2.4 * np.sin(np.pi * t)
            if name == "arrow":
                rows[i, c.B[name]] = m[:3] @ INVERSE[name]
            else:
                free = c.archer(90, 124, drawn=0, near=0.8, flip=-38, low=np.radians(54))
                for part in ("bow", "bow_top", "bow_foot", "string_top", "string_foot"):
                    rows[i, c.B[part]] = m[:3] @ np.linalg.inv(free["bow"]) @ free[part] @ INVERSE[part]


def chariot(clips):
    strike = clips["strike"]
    for i, row in enumerate(strike):
        if i < 10:
            team(row, i / 10)
            carry(row, c.stance(i)["aim"], 1 - c.smooth((i - 3) / 6), loose=1 - c.smooth(i / 3))
        elif 26 < i < c.NOCKS:
            # Keep the lower limb outside the rail while he takes the next arrow.
            stance = c.stance(i)
            stance["flip"] = -9 * c.smooth((i - 26) / 3)
            bow = c.archer(**stance, drawn=0)
            for name in ("bow", "bow_top", "bow_foot", "string_top", "string_foot"):
                row[c.B[name]] = bow[name][:3] @ INVERSE[name]
        elif i >= c.NOCKS:
            k = c.smooth((i - c.NOCKS) / 9)
            # He already has the new arrow on the string. Turn back without drawing it again.
            carry(row, c.stance(i)["aim"], 1, loose=k)
            team(row, (40 - i) / 9)
    for i, row in enumerate(clips["idle"]):
        t = i / len(clips["idle"])
        team(row, idle=t)
        carry(
            row,
            90 + 3 * c.wave(t, 1, 0.1),
            sway=(0.18 * c.wave(t, 1, 0.1), 0.1 * c.wave(t, 1, 0.3), 0.11 * c.wave(t, 2) - 0.11),
            low=1.6 * c.wave(t, 2, 0.2),
        )
    for i, row in enumerate(clips["march"]):
        t = i / len(clips["march"])
        carry(
            row,
            90 + 2 * c.wave(t, 1, 0.2),
            sway=(0.18 * c.wave(t, 1, 0.1), 0.1 * c.wave(t, 2, 0.3), 0.22 * c.wave(t, 2, 0.35) - 0.25),
        )
    archer_fall(clips["fall"], strike[0])
    return strike[0]


def elbow(m):
    """Direction from the line of the arm to the drawing elbow."""
    axis = c.unit(m["draw_hand"][:3, 3] - m["draw_arm"][:3, 3])
    upper = m["draw_forearm"][:3, 3] - m["draw_arm"][:3, 3]
    return c.unit(upper - axis * (upper @ axis))


def archer_fall(fall, rest):
    fall[0] = rest
    start = {name: c.whole(rest[c.B[name]]) @ m for name, m in BUILT.items()}
    for i, row in enumerate(fall[1:10], 1):
        t = i / 13
        if i < 5:
            team(row, i / 5, fall=t)
        limp = c.smooth(t / 0.7)
        # As the car tips he lets both hands come up to brace for the fall.
        # Pause the arms a little on the fastest roll of the car.
        k = np.interp(i, [0, 7, 8, 10], [1, 0.28, 0.22, 0])
        f = c.archer(
            90 - 12 * limp,
            158 - 26 * limp - 34 * k,
            drawn=(1 - 0.75 * limp) * (1 - k),
            near=0.8 * k,
            low=np.radians(58 * limp * (1 - k) + 54 * k),
            sway=(0, 0, -0.8 * limp),
            head=98 - 12 * limp - 42 * k,
        )
        shoulder = f["draw_arm"][:3, 3]
        a, b = elbow(start), elbow(f)
        angle = np.arccos(np.clip(a @ b, -1, 1))
        pole = a * np.sin(angle * k) + b * np.sin(angle * (1 - k))
        basis = start["draw_hand"] * k + f["draw_hand"] * (1 - k)
        hand = c.at(basis, (0, c.PALM, 0))
        f["draw_arm"], f["draw_forearm"], f["draw_hand"] = c.arm_frames(shoulder, hand, basis[:3, 2], basis[:3, 1], pole)
        for name, m in f.items():
            row[c.B[name]] = row[1] @ m @ INVERSE[name]
    drop(fall)


def made(folder, unit):
    info = json.loads((folder / "manifest.json").read_text())
    rows = np.fromfile(folder / "poses.f32", "<f4").reshape(-1, info["bones"], 3, 4)
    clips = {name: rows[k["first"] :][: k["count"]] for name, k in info["clips"].items()}
    rows[0] = war_elephant(clips) if unit == "elephant" else chariot(clips)
    clips["strike"][0] = clips["strike"][-1] = clips["fall"][0] = rows[0]
    if unit == "elephant":
        # idle.made reads row zero from disk. Keep the original intact during verification.
        with TemporaryDirectory() as tmp:
            write(Path(tmp), rows, info)
            return idle.made(Path(tmp), unit)
    info["sha256"]["poses.f32"] = hashlib.sha256(rows.tobytes()).hexdigest()
    return rows, info


def write(folder, rows, info):
    (folder / "poses.f32").write_bytes(rows.tobytes())
    (folder / "manifest.json").write_text(json.dumps(info, sort_keys=True) + "\n")


def build(unit, verify):
    folder = c.PACKS / ("unit-" + unit)
    rows, info = made(folder, unit)
    if not verify:
        write(folder, rows, info)
        return
    original = json.loads((folder / "manifest.json").read_text())
    data = (folder / "poses.f32").read_bytes()
    had = np.frombuffer(data, "<f4")
    if (original["clips"] != info["clips"] or original["poses"] != len(rows)
            or original["sha256"]["poses.f32"] != hashlib.sha256(data).hexdigest()
            or had.size != rows.size or not np.allclose(had, rows.ravel(), atol=1e-4, rtol=0)):
        sys.exit(f"unit-{unit} differs from the rebuilt poses")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", action="store_true", help="compare the poses and clips without changing either pack")
    args = parser.parse_args()
    for unit in ("elephant", "chariot"):
        build(unit, args.verify)
