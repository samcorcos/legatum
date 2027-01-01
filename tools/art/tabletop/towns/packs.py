#!/usr/bin/env python3
"""Rebuild the five Classical to Renaissance towns and wall works (NumPy 1.26.4, Pillow 10.2.0).

    python3 tools/art/tabletop/towns/packs.py --verify   # compare without writing to assets
    python3 tools/art/tabletop/towns/packs.py            # replace the six packs

The original modelling scripts are missing. PR #3238 preserved the whole towns
before #3444 cut them into lots. Read those meshes and paint from Git so even
a missing output folder can be rebuilt. A shallow clone needs the source commit.
"""
import ramparts
import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools/art"))
from town_lots import convert  # noqa: E402
from square import furnish  # noqa: E402
from forum import furnish as classical_furnish  # noqa: E402

SOURCE = "db42803e11116f4ed74a2ba2ae29102f2fbd2680"
TOWNS = ("ancient-town", "classical-city", "medieval-metropolis", "renaissance-town", "renaissance-city")
FILES = ("manifest.json", "mesh.v", "mesh.i", "paint.webp")


def rebuild(folder):
    folder.mkdir()
    for name in FILES:
        blob = f"{SOURCE}:assets/tabletop/{folder.name}/{name}"
        (folder / name).write_bytes(subprocess.check_output(["git", "cat-file", "blob", blob], cwd=ROOT))
    if folder.name != "town-walls":
        convert(folder)
    if folder.name == "town-medieval-metropolis":
        village = folder.with_name("town-medieval-town")
        rebuild(village)
        furnish(folder, village)
    if folder.name == "town-classical-city":
        # The two theatres became exclusive to the later age in #3674.
        path = folder / "manifest.json"
        pack = json.loads(path.read_text())
        for lot in pack["lots"]:
            if lot["model"] in ("town-04", "town-23"):
                lot["part"] = "late"
        path.write_text(json.dumps(pack, sort_keys=True) + "\n")

    if folder.name in ("town-ancient-town", "town-classical-city", "town-walls"):
        ramparts.build(folder)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--verify", action="store_true", help="fail if any shipped file is missing or differs")
    args = parser.parse_args()
    if subprocess.run(["git", "cat-file", "-e", SOURCE], cwd=ROOT).returncode:
        sys.exit(f"Missing original towns. In a shallow clone run git fetch origin {SOURCE} and try again.")
    differences = []
    with tempfile.TemporaryDirectory() as work:
        folders = [Path(work) / f"town-{town}" for town in (*TOWNS, "walls")]
        for folder in folders:
            rebuild(folder)
        # The wall works sample the original city paint before the roofs are tinted.
        classical_furnish(Path(work) / "town-classical-city", Path(work) / "town-ancient-town")
        for folder in folders:
            target = ROOT / "assets/tabletop" / folder.name
            if args.verify:
                for name in FILES:
                    path = target / name
                    if not path.is_file() or path.read_bytes() != (folder / name).read_bytes():
                        differences.append(str(path.relative_to(ROOT)))
            else:
                shutil.copytree(folder, target, dirs_exist_ok=True)
    if differences:
        sys.exit("Missing or different files\n" + "\n".join(differences))
    if args.verify:
        print("All six packs match byte for byte.")


if __name__ == "__main__":
    main()
