#!/usr/bin/env python3
"""Summarize paired legatum-sim shard JSONs from .github/workflows/ai-bench.yml."""

from __future__ import annotations

import argparse
import glob
import json
import math
import os
import sys
from collections import defaultdict
from concurrent.futures import ProcessPoolExecutor


def mcnemar_two_sided_p(gained: int, lost: int) -> float:
    """Exact two-sided binomial p-value for paired discordant wins (overflow-safe in log-space)."""
    n = gained + lost
    if n == 0:
        return 1.0
    k = min(gained, lost)
    log2 = math.log(2.0)
    ln_n_fact = math.lgamma(n + 1)
    # Sum exact binomial probabilities P(X = i) for i = 0..k using lgamma (safe past n = 1,600).
    tail = 0.0
    for i in range(k + 1):
        log_p = ln_n_fact - math.lgamma(i + 1) - math.lgamma(n - i + 1) - n * log2
        tail += math.exp(log_p)
    return min(1.0, 2.0 * tail)


def holm_bonferroni_adjust(p_values: list[float]) -> list[float]:
    """Return Holm-Bonferroni step-down family-wise adjusted p-values in original order."""
    m = len(p_values)
    if m == 0:
        return []
    indexed = sorted(enumerate(p_values), key=lambda kv: kv[1])
    adjusted = [0.0] * m
    running_max = 0.0
    for rank, (orig_idx, p) in enumerate(indexed):
        if not (0.0 <= p <= 1.0) or math.isnan(p):
            raise ValueError(f"p-value must be in [0, 1], got {p!r}")
        adj = min(1.0, p * (m - rank))
        running_max = max(running_max, adj)
        adjusted[orig_idx] = running_max
    return adjusted


def detect_search_player_id(game: dict) -> int | None:
    """Return the player id running search in this game, or None for a plain-Normal game."""
    players = game.get("players") or []
    for p in players:
        if (p.get("brain") or "").startswith("scripted+"):
            return int(p["id"])
    # Shipped Normal can log joint tactical search without an experimental search seat.
    # Use events as a fallback only for older records that omit the brain label.
    for p in players:
        if not p.get("brain") and p.get("search_events"):
            return int(p["id"])
    non_plain = [p for p in players if p.get("brain") not in (None, "", "scripted")]
    if len(non_plain) == 1:
        return int(non_plain[0]["id"])
    return None


def resolve_target_players(seed: int, bg: dict, cg: dict) -> tuple[dict, dict]:
    """Verify matching rosters and pick the same scheduled target seat in both arms."""
    b_players = bg.get("players") or []
    c_players = cg.get("players") or []
    if not b_players or not c_players:
        raise ValueError(f"Seed {seed}: missing players list in non-panic record")

    b_roster = [(int(p["id"]), str(p.get("faction", ""))) for p in b_players]
    c_roster = [(int(p["id"]), str(p.get("faction", ""))) for p in c_players]
    if b_roster != c_roster:
        raise ValueError(f"Seed {seed}: roster mismatch between baseline {b_roster} and candidate {c_roster}")

    b_search = detect_search_player_id(bg)
    c_search = detect_search_player_id(cg)
    if b_search is not None and c_search is not None and b_search != c_search:
        raise ValueError(f"Seed {seed}: mismatched search seat ({b_search} vs {c_search})")

    if b_search is not None:
        target_id = b_search
    elif c_search is not None:
        target_id = c_search
    else:
        # Neither arm used search: follow the deterministic rotation seat (index % players) so
        # plain-vs-plain comparisons match the same seat schedule as --search-rotation.
        idx = int(bg.get("index", 0))
        target_id = int(b_players[idx % len(b_players)]["id"])

    bsp = next((p for p in b_players if int(p["id"]) == target_id), None)
    csp = next((p for p in c_players if int(p["id"]) == target_id), None)
    if bsp is None or csp is None:
        raise ValueError(f"Seed {seed}: target seat {target_id} missing from one arm")
    return bsp, csp


def _compact_game(game: dict) -> dict:
    """Keep only the fields read by `summarize` so multi-process shard IPC stays tiny."""
    slim: dict = {"seed": game["seed"]}
    if "index" in game:
        slim["index"] = game["index"]
    if "panic" in game:
        slim["panic"] = game["panic"]
    players = game.get("players")
    if players is not None:
        slim_players = []
        for p in players:
            sp: dict = {}
            for key in ("id", "faction", "brain", "won", "vp", "rank", "alive", "decision_ms"):
                if key in p:
                    sp[key] = p[key]
            # `detect_search_player_id` only checks whether `search_events` is truthy.
            if p.get("search_events"):
                sp["search_events"] = [1]
            slim_players.append(sp)
        slim["players"] = slim_players
    return slim


def _load_shard_file(path: str) -> tuple[str, list[tuple[int, dict]]]:
    with open(path, encoding="utf-8") as f:
        data = json.load(f)
    return path, [(int(g["seed"]), _compact_game(g)) for g in data.get("games", [])]


def load_prefix(
    directory: str,
    prefix: str,
    expected_shards: int | None = None,
    workers: int | None = None,
) -> dict[int, dict]:
    paths = sorted(glob.glob(os.path.join(directory, f"{prefix}_*.json")))
    if expected_shards is not None:
        expected_files = [os.path.join(directory, f"{prefix}_{i:02d}.json") for i in range(expected_shards)]
        missing_files = [os.path.basename(p) for p in expected_files if not os.path.exists(p)]
        if missing_files:
            raise ValueError(f"Missing {prefix} shard file(s): {', '.join(missing_files)}")
        paths = expected_files

    if workers is None:
        total_bytes = sum(os.path.getsize(p) for p in paths)
        cpu_count = os.cpu_count() or 1
        workers = min(len(paths), cpu_count) if len(paths) >= 2 and total_bytes >= 256 * 1024 else 1

    if workers > 1 and len(paths) >= 2:
        with ProcessPoolExecutor(max_workers=min(workers, len(paths))) as pool:
            loaded = list(pool.map(_load_shard_file, paths))
    else:
        loaded = [_load_shard_file(path) for path in paths]

    games: dict[int, dict] = {}
    for path, entries in loaded:
        for seed, g in entries:
            if seed in games:
                raise ValueError(f"Duplicate seed {seed} in {prefix} shard {os.path.basename(path)}")
            games[seed] = g
    return games


def percentile(sorted_vals: list[float], pct: float) -> float:
    if not sorted_vals:
        return 0.0
    idx = min(len(sorted_vals) - 1, max(0, int(math.ceil(pct * len(sorted_vals))) - 1))
    return sorted_vals[idx]


U64_MAX = (1 << 64) - 1


def plan_shard_seeds(seed_start: int, shards: int, games_per_shard: int) -> list[dict[str, str | int]]:
    """Compute unsigned-safe decimal seed ranges for each shard, rejecting u64 overflow."""
    if shards < 1 or games_per_shard < 1:
        raise ValueError(f"shards ({shards}) and games_per_shard ({games_per_shard}) must be >= 1")
    if seed_start < 0 or seed_start > U64_MAX:
        raise ValueError(f"seed_start must be 0..{U64_MAX}, got {seed_start}")
    seed_end = seed_start + shards * games_per_shard - 1
    if seed_end > U64_MAX:
        raise ValueError(f"seed range {seed_start}..{seed_end} exceeds u64::MAX ({U64_MAX})")
    return [
        {
            "shard": i,
            "seed": str(seed_start + i * games_per_shard),
            "seed_end": str(seed_start + (i + 1) * games_per_shard - 1),
        }
        for i in range(shards)
    ]


def summarize(
    base: dict[int, dict],
    cand: dict[int, dict],
    baseline_label: str,
    candidate_label: str,
    expected_seeds: list[int] | None = None,
    all_factions: bool = False,
) -> str:
    if expected_seeds is not None:
        expected_set = set(expected_seeds)
        missing_base = sorted(expected_set - set(base))
        missing_cand = sorted(expected_set - set(cand))
        if missing_base or missing_cand:
            raise ValueError(
                f"Incomplete seed coverage: missing {len(missing_base)} baseline seed(s) "
                f"and {len(missing_cand)} candidate seed(s)"
            )
        seeds = sorted(expected_seeds)
    else:
        if set(base) != set(cand):
            only_b = sorted(set(base) - set(cand))
            only_c = sorted(set(cand) - set(base))
            raise ValueError(
                f"Unpaired seeds between arms: {len(only_b)} baseline-only, {len(only_c)} candidate-only"
            )
        seeds = sorted(base)

    if not seeds:
        raise ValueError("No paired seeds found between base_*.json and cand_*.json")

    bw = cw = gained = lost = 0
    b_vp = c_vp = b_rk = c_rk = 0.0
    b_el = c_el = b_panics = c_panics = scored = 0
    plain_games = search_games = 0
    b_ms: list[float] = []
    c_ms: list[float] = []
    # Per-faction tallies: games, base wins, cand wins, gained, lost, base VP share, cand VP share.
    by_faction: dict[str, list[float]] = defaultdict(lambda: [0, 0, 0, 0, 0, 0.0, 0.0])

    for s in seeds:
        bg, cg = base[s], cand[s]
        b_pan = bool(bg.get("panic"))
        c_pan = bool(cg.get("panic"))
        if b_pan:
            b_panics += 1
        if c_pan:
            c_panics += 1
        # Panic records may omit or truncate players; skip per-player scoring on panicked pairs.
        if b_pan or c_pan:
            continue

        bsp, csp = resolve_target_players(s, bg, cg)
        scored += 1
        b_win = bool(bsp.get("won"))
        c_win = bool(csp.get("won"))
        bw += int(b_win)
        cw += int(c_win)
        if c_win and not b_win:
            gained += 1
        elif b_win and not c_win:
            lost += 1

        b_tot_vp = sum(max(0, p.get("vp", 0)) for p in bg["players"]) or 1
        c_tot_vp = sum(max(0, p.get("vp", 0)) for p in cg["players"]) or 1
        b_vp += max(0, bsp.get("vp", 0)) / b_tot_vp
        c_vp += max(0, csp.get("vp", 0)) / c_tot_vp
        b_rk += bsp.get("rank", 0)
        c_rk += csp.get("rank", 0)
        b_el += int(not bsp.get("alive", True))
        c_el += int(not csp.get("alive", True))

        if detect_search_player_id(bg) is None and detect_search_player_id(cg) is None:
            plain_games += 1
            for bp, cp in zip(bg["players"], cg["players"]):
                b_ms.extend(bp.get("decision_ms", []))
                c_ms.extend(cp.get("decision_ms", []))
                fac = str(cp.get("faction", "Unknown"))
                fb_win = bool(bp.get("won"))
                fc_win = bool(cp.get("won"))
                by_faction[fac][0] += 1
                by_faction[fac][1] += int(fb_win)
                by_faction[fac][2] += int(fc_win)
                by_faction[fac][3] += int(fc_win and not fb_win)
                by_faction[fac][4] += int(fb_win and not fc_win)
                by_faction[fac][5] += max(0, bp.get("vp", 0)) / b_tot_vp
                by_faction[fac][6] += max(0, cp.get("vp", 0)) / c_tot_vp
        else:
            search_games += 1
            b_ms.extend(bsp.get("decision_ms", []))
            c_ms.extend(csp.get("decision_ms", []))
            fac = str(csp.get("faction", "Unknown"))
            by_faction[fac][0] += 1
            by_faction[fac][1] += int(b_win)
            by_faction[fac][2] += int(c_win)
            by_faction[fac][3] += int(c_win and not b_win)
            by_faction[fac][4] += int(b_win and not c_win)
            by_faction[fac][5] += max(0, bsp.get("vp", 0)) / b_tot_vp
            by_faction[fac][6] += max(0, csp.get("vp", 0)) / c_tot_vp

    n = scored
    abs_wr = ((cw - bw) / n * 100.0) if n else 0.0
    rel_text = f"**{(cw - bw) / bw * 100.0:+.1f}% rel**" if bw > 0 else "n/a rel"
    p_val = mcnemar_two_sided_p(gained, lost)
    b_ms.sort()
    c_ms.sort()

    def ms_stats(vals: list[float]) -> str:
        if not vals:
            return "n/a"
        avg = sum(vals) / len(vals)
        return (
            f"avg {avg:.1f}ms · p50 {percentile(vals, 0.50):.0f}ms · "
            f"p95 {percentile(vals, 0.95):.0f}ms · p99 {percentile(vals, 0.99):.0f}ms · max {vals[-1]:.0f}ms"
        )

    lines = [
        "## Paired AI Benchmark Summary",
        "",
        f"- **Baseline:** `{baseline_label}`",
        f"- **Candidate:** `{candidate_label}`",
        f"- **Paired games:** `{n}` scored / `{len(seeds)}` total (seeds `{seeds[0]}..{seeds[-1]}`, panics: base `{b_panics}`, cand `{c_panics}`)",
        "- **Note:** Pair with the checked-in human-win checkpoint suite (`tools/sim/human_bench.py`) for human-play verification.",
        "",
        "| Metric | Baseline | Candidate | Delta |",
        "|---|---:|---:|---:|",
    ]
    plain_full_lobby = plain_games > 0 and search_games == 0
    if n > 0 and plain_full_lobby:
        lines.extend(
            [
                "| **Mode** | Full-lobby plain-vs-plain (all seats) | Full-lobby plain-vs-plain (all seats) | See Per-Faction Breakdown |",
                f"| **Turn time (all seats)** | {ms_stats(b_ms)} | {ms_stats(c_ms)} | — |",
            ]
        )
    elif n > 0:
        lines.extend(
            [
                f"| **Win rate** | {bw}/{n} ({bw / n * 100:.2f}%) | {cw}/{n} ({cw / n * 100:.2f}%) | {rel_text} ({abs_wr:+.2f} pp) |",
                f"| **Paired flips (McNemar)** | — | +{gained} / -{lost} | `p = {p_val:.4f}` |",
                f"| **VP share** | {b_vp / n * 100:.2f}% | {c_vp / n * 100:.2f}% | {(c_vp - b_vp) / n * 100:+.2f} pp |",
                f"| **Avg rank** | {b_rk / n:.2f} | {c_rk / n:.2f} | {(c_rk - b_rk) / n:+.2f} |",
                f"| **Eliminations** | {b_el} | {c_el} | {c_el - b_el:+d} |",
                f"| **Turn time** | {ms_stats(b_ms)} | {ms_stats(c_ms)} | — |",
            ]
        )
    else:
        lines.append("| **Win rate** | n/a (all panicked) | n/a (all panicked) | — |")

    lines.extend(["", "### Per-Faction Breakdown", ""])
    if plain_full_lobby:
        lines.extend(
            [
                "_Note: plain-vs-plain full-lobby run — counts every seat appearance across all games (duplicate factions in a roster contribute one seat appearance per seat per game)._",
                "",
            ]
        )
    elif all_factions:
        lines.extend(
            [
                "_Note: under `--all-factions --search-rotation`, lineup rotation and search-seat rotation move together, so each target faction faces the same 7-opponent lineup in every shard rather than varied opponent mixes._",
                "",
            ]
        )
    count_col = "Seat appearances" if plain_full_lobby else "Games"
    lines.extend(
        [
            f"| Faction | {count_col} | Baseline | Candidate | Delta | Flips (McNemar) | VP Share Δ |",
            "|---|---:|---:|---:|---:|---:|---:|",
        ]
    )
    for fac in sorted(by_faction):
        fn_f, fbw_f, fcw_f, fg_f, fl_f, fb_vp, fc_vp = by_faction[fac]
        fn, fbw, fcw, fg, fl = int(fn_f), int(fbw_f), int(fcw_f), int(fg_f), int(fl_f)
        f_delta = (fcw - fbw) / fn * 100.0
        f_p = mcnemar_two_sided_p(fg, fl)
        f_vp_delta = (fc_vp - fb_vp) / fn * 100.0
        lines.append(
            f"| {fac} | {fn} | {fbw}/{fn} ({fbw / fn * 100:.1f}%) | "
            f"{fcw}/{fn} ({fcw / fn * 100:.1f}%) | {f_delta:+.1f} pp | "
            f"+{fg}/-{fl} (`p={f_p:.3f}`) | {f_vp_delta:+.2f} pp |"
        )
    lines.append("")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dir", required=True, help="Directory containing base_*.json and cand_*.json")
    parser.add_argument("--baseline-label", default="baseline")
    parser.add_argument("--candidate-label", default="candidate")
    parser.add_argument("--expected-shards", type=int, default=None)
    parser.add_argument("--seed-start", type=int, default=None)
    parser.add_argument("--games-per-shard", type=int, default=None)
    parser.add_argument("--all-factions", action="store_true")
    parser.add_argument("--out", required=True, help="Output Markdown path")
    args = parser.parse_args()

    expected_seeds: list[int] | None = None
    if args.expected_shards is not None and args.seed_start is not None and args.games_per_shard is not None:
        plan_shard_seeds(args.seed_start, args.expected_shards, args.games_per_shard)
        total = args.expected_shards * args.games_per_shard
        expected_seeds = list(range(args.seed_start, args.seed_start + total))

    base = load_prefix(args.dir, "base", expected_shards=args.expected_shards)
    cand = load_prefix(args.dir, "cand", expected_shards=args.expected_shards)
    md = summarize(
        base,
        cand,
        args.baseline_label,
        args.candidate_label,
        expected_seeds=expected_seeds,
        all_factions=args.all_factions,
    )
    with open(args.out, "w", encoding="utf-8") as f:
        f.write(md)
    return 0


if __name__ == "__main__":
    sys.exit(main())
