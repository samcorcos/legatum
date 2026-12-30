#!/usr/bin/env python3
"""Play the same AI games on two simulators and say where they first differ.

  tools/sim/compare_games.py A B             two legatum-sim binaries; exit 1 if any game differs
  tools/sim/compare_games.py --base REF      builds the merge base with REF and this checkout in release,
                                             then prints Markdown for the pull request; exit 0 either way

Two builds of the same source must agree: crates/sim/tests/builds_agree.rs checks that in CI. A change to the
rules or the AI may differ from its base: the second form shows which games it changed.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GAMES = {
    "Normal and random seats, 80 turns": "--games 3 --seed 18446744073709551613 --turn-limit 80 --brain mixed",
    "All Hard, 160 turns": "--games 1 --seed 3200001 --turn-limit 160 --difficulty hard",
}


def play(binary, out):
    """Tapes by (game set, file name)."""
    tapes = {}
    for i, (name, flags) in enumerate(GAMES.items()):
        folder = out / str(i)
        command = [binary, *flags.split(), "--threads", os.environ.get("LEGATUM_COMPARE_THREADS", "4"),
                   "--label", "compare", "--tape-out", folder, "--out-dir", out / "reports"]
        run = subprocess.run(command, capture_output=True, text=True, cwd=ROOT)
        if run.returncode:
            sys.exit(f"{binary} failed:\n{run.stdout}{run.stderr}")
        for path in sorted(folder.glob("*.json")):
            tapes[name, path.stem] = json.loads(path.read_text())
    if not tapes:
        sys.exit(f"{binary} recorded no games")
    return tapes


def difference(a, b):
    """The first difference between two tapes, or None."""
    if a == b:
        return None
    if (a["setup"], a["initial_hash"]) != (b["setup"], b["initial_hash"]):
        return "different start"
    for x, y in zip(a["turns"], b["turns"]):
        if x["orders"] != y["orders"]:
            return f"turn {x['turn']}: the AI gave different orders"
        if x != y:
            return f"turn {x['turn']}: same orders, different result (rules)"
    if len(a["turns"]) != len(b["turns"]):
        return f"one game ended after turn {min(len(a['turns']), len(b['turns']))}"
    return "different recording format"


def compare(a, b):
    """[(game set, game, difference or None)]"""
    with tempfile.TemporaryDirectory(prefix="legatum-compare-") as tmp:
        first, second = play(a, Path(tmp, "a")), play(b, Path(tmp, "b"))
    if first.keys() != second.keys():
        sys.exit(f"the two builds played different games: {sorted(first)} and {sorted(second)}")
    return [(*key, difference(first[key], second[key])) for key in first]


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()


def build(source, target, copy):
    subprocess.run(["cargo", "build", "--release", "-p", "legatum-sim", "--bin", "legatum-sim", "--target-dir", target],
                   cwd=source, check=True)
    shutil.copy2(target / "release" / "legatum-sim", copy)
    return copy


def against_base(ref):
    base = git("merge-base", ref, "HEAD")
    target = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
    target = target if target.is_absolute() else ROOT / target
    with tempfile.TemporaryDirectory(prefix="legatum-base-") as tmp:
        tree = Path(tmp, "base")
        git("worktree", "add", "--detach", str(tree), base)
        try:
            old = build(tree, target, Path(tmp, "old-sim"))
        finally:
            git("worktree", "remove", "--force", str(tree))
        rows = compare(old, build(ROOT, target, Path(tmp, "new-sim")))
    dirty = " with uncommitted changes" if git("status", "--porcelain", "--untracked-files=no") else ""
    print(f"**Changed games:** {sum(d is not None for *_, d in rows)} of {len(rows)}. "
          f"`{git('rev-parse', '--short=10', 'HEAD')}`{dirty} against `{base[:10]}`.\n")
    print("| Games | Game | First difference |\n|---|---|---|")
    for name, game, diff in rows:
        print(f"| {name} | `{game}` | {diff or 'none'} |")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("binaries", nargs="*", type=Path, metavar="BINARY")
    parser.add_argument("--base", metavar="REF")
    args = parser.parse_args()
    if args.base and not args.binaries:
        return against_base(args.base)
    if args.base or len(args.binaries) != 2:
        parser.error("give two binaries, or --base REF")
    rows = compare(*(b.resolve() for b in args.binaries))
    for name, game, diff in rows:
        print(f"{name}, {game}: {diff or 'same'}")
    return int(any(d for *_, d in rows))


if __name__ == "__main__":
    sys.exit(main())
