"""Take an animal's shape and skin out of its published file, once, into source.npz.

python3 -I extract.py model.glb source.npz [parts.json]

"Elephant" by SDPM Esare (sdpm), CC BY 4.0, unless another animal's parts.json is named. That file says where the model
comes from and its SHA-256.
"""

import hashlib
import io
import json
from pathlib import Path
import struct
import sys

import numpy as np
from PIL import Image

WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}
KIND = {5123: "<u2", 5125: "<u4", 5126: "<f4"}


def main(glb, out, parts=Path(__file__).parent / "parts.json"):
    data = Path(glb).read_bytes()
    assert hashlib.sha256(data).hexdigest() == json.loads(Path(parts).read_text())["source"]["sha256"], "Not the file in parts.json"
    size = struct.unpack("<I", data[12:16])[0]
    scene, blob = json.loads(data[20 : 20 + size]), data[28 + size :]

    def view(i):
        v = scene["bufferViews"][i]
        start = v.get("byteOffset", 0)
        return blob[start : start + v["byteLength"]], v.get("byteStride")

    def rows(i):
        a = scene["accessors"][i]
        raw, stride = view(a["bufferView"])
        cell = np.dtype((KIND[a["componentType"]], (WIDTH[a["type"]],)))
        raw = raw[a.get("byteOffset", 0) :]
        return np.ndarray(a["count"], cell, raw, strides=stride or cell.itemsize)

    mesh = scene["meshes"][0]["primitives"][0]
    p, uv = (rows(mesh["attributes"][k]) for k in ("POSITION", "TEXCOORD_0"))
    faces = rows(mesh["indices"]).reshape(-1, 3)
    skin = Image.open(io.BytesIO(view(scene["images"][0]["bufferView"])[0])).convert("RGB")
    packed = io.BytesIO()
    skin.save(packed, "WEBP", quality=86, method=6)
    # A thousandth of its height is far finer than anything drawn.
    np.savez_compressed(
        out,
        p=np.rint(p * 800).astype("<i2"),
        uv=np.rint(uv * 65535).astype("<u2"),
        faces=faces.astype("<u2"),
        skin=np.frombuffer(packed.getvalue(), "u1"),
    )


if __name__ == "__main__":
    main(*sys.argv[1:])
