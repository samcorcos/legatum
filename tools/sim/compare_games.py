#!/usr/bin/env python3
"""Play the same AI games on two simulators and say where they first differ.

  tools/sim/compare_games.py A B             two legatum-sim binaries; exit 1 if any game differs
  tools/sim/compare_games.py --base REF      builds the merge base with REF and this checkout in release,
                                             then prints Markdown for the pull request; exit 0 either way

Two builds of the same source must agree: crates/sim/tests/builds_agree.rs checks that in CI. A change to the
rules or the AI may differ from its base: the second form shows which games it changed.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# The runner tests play the first two sets as well. They leave out Industry and deals; the last set has both, as
# the shipped game does. Values: first seed, number of games, other flags.
GAMES = {
    "Easy and random seats, 80 turns": (2**64 - 3, 3, "--turn-limit 80 --brain mixed --no-industry --no-deals"),
    "All Normal, 160 turns": (3_200_001, 1, "--turn-limit 160 --difficulty hard --no-industry --no-deals"),
    "All Normal, shipped rules, 160 turns": (3_200_001, 1, "--turn-limit 160 --difficulty hard"),
}


def _play_one(binary, out, seed, index, flags):
    """Play a single game (seed + index) with one worker thread and return its parsed tape."""
    game_seed = seed + index
    folder = out / "tapes"
    command = [
        binary,
        "--seed", str(game_seed),
        "--games", "1",
        *flags.split(),
        "--threads", "1",
        "--label", "compare",
        "--tape-out", folder,
        "--out-dir", out / "reports",
    ]
    run = subprocess.run(command, capture_output=True, text=True, cwd=ROOT)
    if run.returncode:
        sys.exit(f"{binary} failed:\n{run.stdout}{run.stderr}")
    expected = [f"game-00000-seed-{game_seed}"]
    found = sorted(path.stem for path in folder.glob("*.json"))
    if found != expected:
        sys.exit(f"{binary} recorded {found}, expected {expected}")
    return json.loads((folder / f"{expected[0]}.json").read_text())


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
    games = [(name, seed, n, flags) for name, (seed, count, flags) in GAMES.items() for n in range(count)]
    threads = int(os.environ.get("LEGATUM_COMPARE_THREADS", "4"))
    with tempfile.TemporaryDirectory(prefix="legatum-compare-") as tmp, ThreadPoolExecutor(threads) as pool:
        jobs = {}
        # The long Normal games are last in GAMES: start them first so no worker sits idle at the end.
        for i, (_, seed, n, flags) in reversed(list(enumerate(games))):
            jobs[i] = [pool.submit(_play_one, binary, Path(tmp, f"{side}{i}"), seed, n, flags)
                       for side, binary in (("a", a), ("b", b))]
        return [(name, f"game-{n:05}-seed-{seed + n}", difference(*(job.result() for job in jobs[i])))
                for i, (name, seed, n, _) in enumerate(games)]


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, text=True).stdout.strip()


def build(source, target):
    subprocess.run(["cargo", "build", "--release", "-p", "legatum-sim", "--bin", "legatum-sim", "--target-dir", target],
                   cwd=source, check=True)
    return target / "release" / "legatum-sim"


def against_base(ref):
    base = git("merge-base", ref, "HEAD")
    target = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
    target = target if target.is_absolute() else ROOT / target
    with tempfile.TemporaryDirectory(prefix="legatum-base-") as tmp:
        tree = Path(tmp, "base")
        git("worktree", "add", "--detach", str(tree), base)
        try:
            # Its own target folder: two worktrees that share one can leave a stale binary behind.
            old = build(tree, Path(tmp, "target"))
        finally:
            git("worktree", "remove", str(tree))
        rows = compare(old, build(ROOT, target))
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
