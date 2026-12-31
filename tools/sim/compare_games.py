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
    "Normal and random seats, 80 turns": (2**64 - 3, 3, "--turn-limit 80 --brain mixed --no-industry --no-deals"),
    "All Hard, 160 turns": (3_200_001, 1, "--turn-limit 160 --difficulty hard --no-industry --no-deals"),
    "All Hard, shipped rules, 160 turns": (3_200_001, 1, "--turn-limit 160 --difficulty hard"),
}


def _threads():
    raw = os.environ.get("LEGATUM_COMPARE_THREADS", "4")
    try:
        n = int(raw)
    except ValueError:
        sys.exit(f"LEGATUM_COMPARE_THREADS must be a positive integer, got {raw!r}")
    if n < 1:
        sys.exit(f"LEGATUM_COMPARE_THREADS must be >= 1, got {n}")
    return n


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
        raise RuntimeError(f"{binary} failed:\n{run.stdout}{run.stderr}")
    expected = [f"game-00000-seed-{game_seed}"]
    found = sorted(path.stem for path in folder.glob("*.json"))
    if found != expected:
        raise RuntimeError(f"{binary} recorded {found}, expected {expected}")
    return json.loads((folder / f"{expected[0]}.json").read_text())


def _ordered_tasks(binaries_and_dirs):
    """Schedule longest games (160-turn Hard) first so all worker threads stay busy across both binaries."""
    # Reverse GAMES order puts the two 160-turn All Hard sets ahead of the three 80-turn Mixed games.
    tasks = []
    for set_idx, (name, (seed, games, flags)) in reversed(list(enumerate(GAMES.items()))):
        for n in range(games):
            for side, binary, base_out in binaries_and_dirs:
                key = (name, f"game-{n:05}-seed-{seed + n}")
                tasks.append((side, key, binary, base_out / f"{set_idx}-{n}", seed, n, flags))
    return tasks


def _run_tasks(binaries_and_dirs):
    """Run all games across one or more binaries concurrently, scheduling 160-turn Hard games first."""
    tasks = _ordered_tasks(binaries_and_dirs)
    results = {side: {} for side, _, _ in binaries_and_dirs}
    try:
        with ThreadPoolExecutor(max_workers=min(_threads(), len(tasks))) as pool:
            futures = {
                (side, key): pool.submit(_play_one, binary, task_out, seed, n, flags)
                for side, key, binary, task_out, seed, n, flags in tasks
            }
            for (side, key), future in futures.items():
                results[side][key] = future.result()
    except RuntimeError as exc:
        sys.exit(str(exc))
    ordered = {}
    for side in results:
        ordered[side] = {
            (name, f"game-{n:05}-seed-{seed + n}"): results[side][(name, f"game-{n:05}-seed-{seed + n}")]
            for name, (seed, games, _) in GAMES.items()
            for n in range(games)
        }
    return ordered


def play(binary, out):
    """Tapes by (game set, file name)."""
    return _run_tasks([("single", binary, out)])["single"]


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
        results = _run_tasks([("a", a, Path(tmp, "a")), ("b", b, Path(tmp, "b"))])
    return [(*key, difference(results["a"][key], results["b"][key])) for key in results["a"]]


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
