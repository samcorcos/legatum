"""Check the Combat Drone's supports in every pose and both levels. Run from the
repository root with Python and NumPy, after `build.py`."""

import hashlib
import json

import numpy as np

from build import CORNER, PACK, RING, RODS, source, tops


def heights(point, triangles):
    """Where the upright line through `point` meets the triangles."""
    a, b, c = (triangles[:, i] for i in range(3))
    u, v, w = b[:, :2] - a[:, :2], c[:, :2] - a[:, :2], point[:2] - a[:, :2]
    area = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
    flat = np.abs(area) < 1e-9
    area = np.where(flat, 1, area)
    s = (w[:, 0] * v[:, 1] - w[:, 1] * v[:, 0]) / area
    t = (u[:, 0] * w[:, 1] - u[:, 1] * w[:, 0]) / area
    hit = ~flat & (s >= 0) & (t >= 0) & (s + t <= 1)
    return (a[:, 2] + s * (b[:, 2] - a[:, 2]) + t * (c[:, 2] - a[:, 2]))[hit]


def main():
    now = {f: (PACK / f).read_bytes() for f in ("mesh.v", "mesh.i", "skin.v", "poses.f32", "paint.webp")}
    manifest = json.loads((PACK / "manifest.json").read_text())
    old = json.loads(source("manifest.json"))
    for file, data in now.items():
        assert hashlib.sha256(data).hexdigest() == manifest["sha256"][file], file
        assert file == "skin.v" or data == source(file), f"{file} changed"
    manifest["sha256"].pop("skin.v"), old["sha256"].pop("skin.v")
    assert manifest == old, "more than the skin's hash changed"

    corners = np.frombuffer(now["mesh.v"], CORNER)
    indices = np.frombuffer(now["mesh.i"], "<u2").astype(int)
    before = np.frombuffer(source("skin.v"), "u1").reshape(-1, 8)
    skin = np.frombuffer(now["skin.v"], "u1").reshape(-1, 8)
    levels = manifest["models"]["drones"]["levels"]
    expected = np.sort(np.concatenate([tops(sum(l["corners"])).ravel() for l in levels]))
    assert np.array_equal(np.flatnonzero((skin != before).any(1)), expected), "other weights changed"
    assert (skin[expected] == [1, 0, 0, 0, 255, 0, 0, 0]).all()
    poses = np.frombuffer(now["poses.f32"], "<f4").reshape(manifest["poses"], -1, 3, 4).astype(float)

    for number, level in enumerate(levels):
        (first, count), (start, size) = level["corners"], level["indices"]
        rest = np.c_[corners["p"][first : first + count], np.ones(count)].astype(float)
        bone = skin[first : first + count, 0]
        faces = indices[start : start + size].reshape(-1, 3)
        top = tops(count)
        hull = faces[(bone[faces] == 1).all(1) & (faces < count - 2 * RODS * RING).all(1)]
        sides = faces[(faces >= count - 2 * RODS * RING).all(1)]
        assert len(sides) == 2 * RODS * RING
        depth, cover, lean, length, facing = [], [], [], [], []
        for index, pose in enumerate(poses):
            p = np.einsum("nij,nj->ni", pose[bone], rest)
            if index == 0:
                assert np.abs(p - rest[:, :3]).max() < 1e-4, "the rest pose moved"
            feet = top - RING
            assert np.array_equal(p[feet], np.einsum("ij,rnj->rni", pose[0], rest[feet]))
            assert np.abs(p[feet] - rest[feet, :3]).max() < 1e-4, "a foot moved"
            for ring, foot in zip(top, feet):
                tip, base = p[ring].mean(0), p[foot].mean(0)
                # Undo the hull's own turn, so that "above" and "below" are the drone's.
                back = np.linalg.inv(np.vstack([pose[1], [0, 0, 0, 1]]))
                local = (np.c_[p, np.ones(len(p))] @ back.T)[:, :3]
                own = local[ring].mean(0)
                near = heights(own, local[hull])
                below, above = near[near < own[2]], near[near > own[2]]
                assert len(below) and len(above), f"level {number} pose {index}: a tip is outside its hull"
                depth.append(own[2] - below.min()), cover.append(above.max() - own[2])
                for share in np.linspace(0, 1, 14)[1:-1]:
                    point = back[:3] @ np.r_[base + share * (tip - base), 1]
                    skins = heights(point, local[hull])
                    assert not len(skins) or skins.max() > point[2], f"pose {index}: a support comes out on top"
                axis = tip - base
                length.append(np.linalg.norm(axis))
                lean.append(np.degrees(np.arccos(axis[2] / length[-1])))
            a, b, c = (p[sides[:, i]] for i in range(3))
            normal = np.cross(c - a, b - a)  # The pack is wound clockwise.
            which = (sides[:, 0] - (count - 2 * RODS * RING)) // (2 * RING)
            out = (a + b + c) / 3 - ((p[top].mean(1) + p[feet].mean(1)) / 2)[which]
            axis = (p[top].mean(1) - p[feet].mean(1))[which]
            axis /= np.linalg.norm(axis, axis=1)[:, None]
            out -= (out * axis).sum(1)[:, None] * axis
            facing.append((normal * out).sum(1) / np.linalg.norm(normal, axis=1) / np.linalg.norm(out, axis=1))
        facing = np.array(facing)
        assert (facing > 0).all(), f"a support's side turned inside out: {np.argwhere(facing <= 0)[:4]}"
        print(
            f"level {number}: {len(poses)} poses, tip {min(depth):.2f} to {max(depth):.2f} into the hull, "
            f"{min(cover):.2f} below its top at least; support {min(length):.2f} to {max(length):.2f} long, "
            f"leans {max(lean):.1f} degrees at most; least outward facing {facing.min():.2f}"
        )


if __name__ == "__main__":
    main()
