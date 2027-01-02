#!/usr/bin/env python3
"""Faction-AI Ratchet Census & Ledger helper (#1160).

Dispatches six-player randomized Normal censuses through `.github/workflows/ai-bench.yml`
and summarizes downloaded shard JSONs (single or pooled disjoint dispatches) into
a descriptive faction leaderboard with 95% Wilson intervals, survival/
economy/elimination triage metrics, and paired before/after checks (with exact
McNemar p-values, exact seat-by-seat roster verification, expected-seed coverage
verification, panic accounting, and non-target-lobby diff verification).

Standard library only; reuses shard/pair validation helpers from
`tools/sim/summarize_matrix.py`.
"""

from __future__ import annotations

import argparse
import glob
import gzip
import json
import math
import os
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path
from typing import Any

# Allow importing sibling `summarize_matrix.py` whether invoked as a script or module.
_THIS_DIR = str(Path(__file__).resolve().parent)
if _THIS_DIR not in sys.path:
    sys.path.insert(0, _THIS_DIR)

import summarize_matrix  # noqa: E402

# Deterministic disjoint seed blocks (100,000 seeds apart) so rolling censuses rotate cleanly.
SEED_BLOCK_BASE = 1_210_001
SEED_BLOCK_STRIDE = 100_000
# #1160 keeps the observed seat floor. Six seats per game across 14 factions
# reach that floor on average at 3,584 games, but any one faction can draw fewer.
CENSUS_PLAYERS = 6
CENSUS_FACTIONS = frozenset({
    "Switzerland", "India", "Byzantium", "Germany", "Celts", "Mongols", "Sparta",
    "Athens", "Aztecs", "Egypt", "Rome", "Russia", "Inca", "Mali",
})
SELECTION_MIN_SEATS_PER_FACTION = 1536
SELECTION_MIN_GAMES = math.ceil(SELECTION_MIN_SEATS_PER_FACTION * len(CENSUS_FACTIONS) / CENSUS_PLAYERS)


def wilson_ci(wins: int, n: int, z: float = 1.959963984540054) -> tuple[float, float]:
    """95% Wilson score interval for a binomial proportion (in percent)."""
    if n <= 0:
        return (0.0, 0.0)
    p = wins / n
    z2 = z * z
    denom = 1.0 + z2 / n
    center = (p + z2 / (2.0 * n)) / denom
    half = (z * math.sqrt((p * (1.0 - p) + z2 / (4.0 * n)) / n)) / denom
    return (max(0.0, (center - half) * 100.0), min(100.0, (center + half) * 100.0))


def mcnemar_two_sided_p(gained: int, lost: int) -> float:
    """Exact two-sided binomial p-value for paired discordant flips."""
    return summarize_matrix.mcnemar_two_sided_p(gained, lost)


def seed_start_for_block(block: int) -> int:
    if block < 0:
        raise ValueError("seed block must be >= 0")
    return SEED_BLOCK_BASE + block * SEED_BLOCK_STRIDE


def build_expected_seeds(seed_start: int, total_games: int) -> list[int]:
    """Build an exact contiguous expected-seed list using summarize_matrix's u64-safe planner."""
    plan = summarize_matrix.plan_shard_seeds(seed_start, shards=1, games_per_shard=total_games)
    start = int(plan[0]["seed"])
    end = int(plan[0]["seed_end"])
    return list(range(start, end + 1))


def _load_json(path: str) -> dict[str, Any]:
    opener = gzip.open if path.endswith(".gz") else open
    with opener(path, "rt", encoding="utf-8") as fh:
        return json.load(fh)


def find_shard_files(root: str, prefix: str) -> list[str]:
    patterns = [
        os.path.join(root, f"ai-bench-shard-*/{prefix}_*.json"),
        os.path.join(root, f"ai-bench-shard-*/{prefix}_*.json.gz"),
        os.path.join(root, f"{prefix}_*.json"),
        os.path.join(root, f"{prefix}_*.json.gz"),
    ]
    found: set[str] = set()
    for pat in patterns:
        found.update(glob.glob(pat))
    return sorted(found)


def _check_expected_shards(root: str, prefix: str, files: list[str], expected_shards: int) -> None:
    if expected_shards < 1:
        raise ValueError(f"expected_shards must be >= 1, got {expected_shards}")
    found_indices: set[int] = set()
    for path in files:
        base = os.path.basename(path)
        stem = base[:-3] if base.endswith(".gz") else base
        if stem.endswith(".json"):
            stem = stem[:-5]
        suffix = stem.removeprefix(f"{prefix}_")
        if suffix.isdigit():
            found_indices.add(int(suffix))
    missing = [f"{prefix}_{i:02d}" for i in range(expected_shards) if i not in found_indices]
    if missing:
        raise ValueError(f"Missing {prefix} shard file(s) under {root}: {', '.join(missing)}")


def load_games(
    roots: str | list[str],
    prefix: str,
    expected_shards: int | None = None,
) -> dict[int, dict[str, Any]]:
    root_list = [roots] if isinstance(roots, str) else list(roots)
    if not root_list:
        raise ValueError("At least one shard directory is required")
    games: dict[int, dict[str, Any]] = {}
    for root in root_list:
        files = find_shard_files(root, prefix)
        if not files:
            raise ValueError(f"No {prefix}_*.json(.gz) files found under {root}")
        if expected_shards is not None:
            _check_expected_shards(root, prefix, files, expected_shards)
        for path in files:
            data = _load_json(path)
            command = (data.get("meta") or {}).get("command") or []
            random_all_factions = isinstance(command, list) and "--random-all-factions" in command
            for game in data.get("games") or []:
                seed = int(game["seed"])
                if seed in games:
                    raise ValueError(f"Duplicate seed {seed} in {prefix} shard {path}")
                games[seed] = {**game, "_random_all_factions": random_all_factions}
    return games


def _count_field(val: Any) -> int:
    if isinstance(val, list):
        return len(val)
    if isinstance(val, dict):
        return int(sum(val.values()))
    return int(val or 0)


def _observed_checkpoint_mean(rows: list[dict[str, Any]], turn_key: str) -> tuple[float | None, int]:
    vals = [
        int(v)
        for r in rows
        if (v := (r.get("cities_at_turns") or {}).get(turn_key)) is not None
    ]
    if not vals:
        return (None, 0)
    return (statistics.mean(vals), len(vals))


def _game_panicked(game: dict[str, Any]) -> bool:
    return bool(game.get("panic"))


def _verify_expected_seeds(
    games: dict[int, dict[str, Any]],
    expected_seeds: list[int],
    arm_label: str,
) -> list[int]:
    expected_set = set(expected_seeds)
    actual_set = set(games)
    missing = sorted(expected_set - actual_set)
    extra = sorted(actual_set - expected_set)
    if missing or extra:
        raise ValueError(
            f"Incomplete seed coverage in {arm_label}: "
            f"missing {len(missing)} expected seed(s), {len(extra)} unexpected seed(s)"
        )
    return sorted(expected_seeds)


def summarize_single(
    games: dict[int, dict[str, Any]],
    expected_seeds: list[int] | None = None,
) -> tuple[list[dict[str, Any]], dict[str, Any]]:
    if expected_seeds is not None:
        seeds = _verify_expected_seeds(games, expected_seeds, "census")
    else:
        seeds = sorted(games)

    by_fac: dict[str, list[dict[str, Any]]] = defaultdict(list)
    panics = 0
    scored_games = 0
    random_lobbies = 0
    census_lobbies = 0
    for seed in seeds:
        g = games[seed]
        if _game_panicked(g):
            panics += 1
            continue
        scored_games += 1
        winners = set(g.get("winner_players") or [])
        turns = int(g.get("turns") or 0)
        players = g.get("players") or []
        if g.get("_random_all_factions"):
            random_lobbies += 1
        if (
            len(players) == CENSUS_PLAYERS
            and len({p["id"] for p in players}) == CENSUS_PLAYERS
            and len({p.get("team") for p in players if p.get("team") is not None}) == CENSUS_PLAYERS
            and len({p["faction"] for p in players}) == CENSUS_PLAYERS
            and all(p.get("difficulty") == "Hard" for p in players)
        ):
            census_lobbies += 1
        for p in players:
            row = dict(p)
            row["_won"] = p["id"] in winners
            row["_game_turns"] = turns
            by_fac[str(p["faction"])].append(row)

    out: list[dict[str, Any]] = []
    for fac, rows in by_fac.items():
        n = len(rows)
        wins = sum(1 for r in rows if r["_won"])
        alive_rows = [r for r in rows if r.get("alive")]
        dead_rows = [r for r in rows if not r.get("alive")]
        alive = len(alive_rows)
        lo, hi = wilson_ci(wins, n)
        c50, c50_n = _observed_checkpoint_mean(rows, "50")
        c100, c100_n = _observed_checkpoint_mean(rows, "100")
        endc = statistics.mean(int(r.get("cities") or 0) for r in rows)
        alive_endc = statistics.mean(int(r.get("cities") or 0) for r in alive_rows) if alive_rows else 0.0
        tech = statistics.mean(int(r.get("techs") or 0) for r in rows)
        bld = statistics.mean(_count_field(r.get("buildings_completed")) for r in rows)
        vp = statistics.mean(int(r.get("vp") or 0) for r in rows)
        capg = statistics.mean(int(r.get("cities_captured") or 0) for r in rows)
        lost = statistics.mean(int(r.get("cities_lost") or 0) for r in rows)
        wars = statistics.mean(_count_field(r.get("wars_declared")) for r in rows)
        el_lt60 = sum(1 for r in dead_rows if (r.get("eliminated_turn") or 9999) < 60)
        el_60_159 = sum(1 for r in dead_rows if 60 <= (r.get("eliminated_turn") or 9999) < 160)
        el_ge160 = sum(1 for r in dead_rows if (r.get("eliminated_turn") or 0) >= 160)
        el_turns = [int(r["eliminated_turn"]) for r in dead_rows if r.get("eliminated_turn")]
        out.append(
            {
                "faction": fac,
                "n": n,
                "wins": wins,
                "wr": 100.0 * wins / n if n else 0.0,
                "ci_lo": lo,
                "ci_hi": hi,
                "alive_pct": 100.0 * alive / n if n else 0.0,
                "wr_alive": 100.0 * wins / alive if alive else 0.0,
                "vp": vp,
                "c50": c50,
                "c50_n": c50_n,
                "c100": c100,
                "c100_n": c100_n,
                "endc": endc,
                "alive_endc": alive_endc,
                "tech": tech,
                "bld": bld,
                "capg": capg,
                "lost": lost,
                "wars_decl": wars,
                "elim_lt60_pct": 100.0 * el_lt60 / n if n else 0.0,
                "elim_mid_pct": 100.0 * el_60_159 / n if n else 0.0,
                "elim_late_pct": 100.0 * el_ge160 / n if n else 0.0,
                "elim_turn": statistics.mean(el_turns) if el_turns else 0.0,
            }
        )
    out.sort(key=lambda r: (-r["wr"], r["faction"]))
    meta: dict[str, Any] = {
        "total_games": len(seeds),
        "scored_games": scored_games,
        "panics": panics,
        "factions_seen": len(out),
        "coverage_verified": expected_seeds is not None,
        "random_lobbies": random_lobbies,
        "census_lobbies": census_lobbies,
    }
    return out, meta


def paired_target_report(
    base_games: dict[int, dict[str, Any]],
    cand_games: dict[int, dict[str, Any]],
    target_faction: str,
    expected_seeds: list[int] | None = None,
) -> dict[str, Any]:
    if expected_seeds is not None:
        _verify_expected_seeds(base_games, expected_seeds, "baseline")
        seeds = _verify_expected_seeds(cand_games, expected_seeds, "candidate")
    else:
        if set(base_games) != set(cand_games):
            only_b = sorted(set(base_games) - set(cand_games))
            only_c = sorted(set(cand_games) - set(base_games))
            raise ValueError(
                f"Unpaired seeds between arms: {len(only_b)} baseline-only, {len(only_c)} candidate-only"
            )
        seeds = sorted(base_games)

    if not seeds:
        raise ValueError("No paired seeds found between baseline and candidate shards")

    seats = 0
    scored_games = 0
    base_panics = 0
    cand_panics = 0
    b_wins = c_wins = gained = lost = 0
    b_alive = c_alive = 0
    b_vp_sum = c_vp_sum = 0.0
    non_target_games = 0
    non_target_diffs = 0

    for seed in seeds:
        bg, cg = base_games[seed], cand_games[seed]
        b_pan = _game_panicked(bg)
        c_pan = _game_panicked(cg)
        if b_pan:
            base_panics += 1
        if c_pan:
            cand_panics += 1
        if b_pan or c_pan:
            continue

        # Reuse summarize_matrix's exact (id, faction) seat-by-seat roster validation.
        summarize_matrix.resolve_target_players(seed, bg, cg)
        scored_games += 1
        b_players = bg["players"]
        c_players = cg["players"]
        has_target = any(p["faction"] == target_faction for p in b_players)
        if not has_target:
            non_target_games += 1
            b_sig = (
                bg.get("turns"),
                bg.get("winner_players"),
                [(p["id"], p["vp"], p["cities"], p["alive"]) for p in b_players],
            )
            c_sig = (
                cg.get("turns"),
                cg.get("winner_players"),
                [(p["id"], p["vp"], p["cities"], p["alive"]) for p in c_players],
            )
            if b_sig != c_sig:
                non_target_diffs += 1
            continue

        b_wset = set(bg.get("winner_players") or [])
        c_wset = set(cg.get("winner_players") or [])
        b_tot_vp = sum(max(0, int(p.get("vp") or 0)) for p in b_players) or 1
        c_tot_vp = sum(max(0, int(p.get("vp") or 0)) for p in c_players) or 1
        for bp, cp in zip(b_players, c_players):
            if bp["faction"] != target_faction:
                continue
            seats += 1
            bw = bp["id"] in b_wset
            cw = cp["id"] in c_wset
            b_wins += int(bw)
            c_wins += int(cw)
            gained += int(cw and not bw)
            lost += int(bw and not cw)
            b_alive += int(bool(bp.get("alive")))
            c_alive += int(bool(cp.get("alive")))
            b_vp_sum += max(0, int(bp.get("vp") or 0)) / b_tot_vp
            c_vp_sum += max(0, int(cp.get("vp") or 0)) / c_tot_vp

    return {
        "faction": target_faction,
        "paired_games": len(seeds),
        "scored_games": scored_games,
        "coverage_verified": expected_seeds is not None,
        "base_panics": base_panics,
        "cand_panics": cand_panics,
        "seats": seats,
        "base_wins": b_wins,
        "cand_wins": c_wins,
        "base_wr": 100.0 * b_wins / seats if seats else 0.0,
        "cand_wr": 100.0 * c_wins / seats if seats else 0.0,
        "delta_pp": 100.0 * (c_wins - b_wins) / seats if seats else 0.0,
        "gained": gained,
        "lost": lost,
        "mcnemar_p": mcnemar_two_sided_p(gained, lost),
        "base_alive_pct": 100.0 * b_alive / seats if seats else 0.0,
        "cand_alive_pct": 100.0 * c_alive / seats if seats else 0.0,
        "base_vp_share": 100.0 * b_vp_sum / seats if seats else 0.0,
        "cand_vp_share": 100.0 * c_vp_sum / seats if seats else 0.0,
        "non_target_games": non_target_games,
        "non_target_diffs": non_target_diffs,
    }


def _fmt_checkpoint(mean_val: float | None, obs: int, total: int) -> str:
    if mean_val is None:
        return "n/a (0)"
    if obs < total:
        return f"{mean_val:.2f} ({obs}/{total})"
    return f"{mean_val:.2f}"


def describe_sample_status(
    rows: list[dict[str, Any]],
    meta: dict[str, Any] | None,
    *,
    pooled_dirs: int = 1,
) -> str:
    """Return an explicit descriptive status covering faction count, games, seats, and provenance."""
    observed_factions = {r["faction"] for r in rows}
    expected_count = len(CENSUS_FACTIONS)
    min_seats = min((r["n"] for r in rows), default=0)
    sample = meta or {}
    scored_games = int(sample.get("scored_games") or 0)
    coverage_verified = bool(sample.get("coverage_verified"))
    caveats: list[str] = []
    if missing := CENSUS_FACTIONS - observed_factions:
        caveats.append(f"incomplete faction coverage ({expected_count - len(missing)}/{expected_count})")
    if unexpected := observed_factions - CENSUS_FACTIONS:
        caveats.append(f"unexpected factions ({', '.join(sorted(unexpected))})")
    if scored_games < SELECTION_MIN_GAMES:
        caveats.append(f"{scored_games} < {SELECTION_MIN_GAMES} scored games")
    if min_seats < SELECTION_MIN_SEATS_PER_FACTION:
        caveats.append(f"{min_seats} < {SELECTION_MIN_SEATS_PER_FACTION} seats/faction")
    if not coverage_verified:
        caveats.append("unverified seed coverage")
    if not scored_games or sample.get("census_lobbies") != scored_games:
        caveats.append("six-player Normal FFA roster not verified for every scored game")
    if not scored_games or sample.get("random_lobbies") != scored_games:
        caveats.append("random all-faction draw not verified for every scored game")
    if pooled_dirs > 1:
        caveats.append(f"pooled across {pooled_dirs} directories (cross-dispatch provenance unverified)")
    if caveats:
        return f"descriptive only ({'; '.join(caveats)})"
    return (
        f"descriptive full-coverage sample "
        f"({expected_count}/{expected_count} factions, "
        f"{scored_games} games, >= {SELECTION_MIN_SEATS_PER_FACTION} seats/faction, verified seeds)"
    )


def render_markdown(
    rows: list[dict[str, Any]],
    title: str,
    run_id: str | None,
    commit: str | None,
    seeds_desc: str,
    active: set[str],
    cooldown: set[str],
    paired: dict[str, Any] | None = None,
    meta: dict[str, Any] | None = None,
    pooled_dirs: int = 1,
) -> str:
    top_wr = rows[0]["wr"] if rows else 0.0
    bot_wr = rows[-1]["wr"] if rows else 0.0
    ratio = (top_wr / bot_wr) if bot_wr > 0 else float("inf")
    panics = (meta or {}).get("panics", 0)
    scored_games = (meta or {}).get("scored_games")
    total_games = (meta or {}).get("total_games")
    game_note = (
        f" · **Scored:** `{scored_games}/{total_games}` (`panics: {panics}`)"
        if scored_games is not None and total_games is not None
        else f" · **Panics:** `{panics}`"
    )
    status_note = describe_sample_status(rows, meta, pooled_dirs=pooled_dirs)
    lines = [
        f"# {title}",
        "",
        f"- **Run ID:** `{run_id or 'local'}` · **Commit:** `{commit or 'unknown'}` · **Seeds:** `{seeds_desc}`{game_note}",
        f"- **Sample status:** {status_note}",
        f"- **Best / Worst WR ratio:** `{top_wr:.2f}% / {bot_wr:.2f}% = {ratio:.2f}x` (Pillar 8 target `<= 1.50x`)",
        f"- **Active slots:** `{', '.join(sorted(active)) or 'none'}` · **Cooldown:** `{', '.join(sorted(cooldown)) or 'none'}`",
        "",
        "| Rank | Faction | Seats | WR% (95% Wilson) | Alive% | WR\\|Alv | VP | C50 | C100 | EndC | AlvEndC | Tech | Bld | <T60% | T60-159% | >=T160% | ElimT |",
        "|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for idx, r in enumerate(rows, 1):
        c50_s = _fmt_checkpoint(r["c50"], r.get("c50_n", r["n"]), r["n"])
        c100_s = _fmt_checkpoint(r["c100"], r.get("c100_n", r["n"]), r["n"])
        lines.append(
            f"| {idx} | {r['faction']} | {r['n']} | "
            f"{r['wr']:.2f}% [{r['ci_lo']:.1f}, {r['ci_hi']:.1f}] | "
            f"{r['alive_pct']:.1f}% | {r['wr_alive']:.1f}% | {r['vp']:.2f} | "
            f"{c50_s} | {c100_s} | {r['endc']:.2f} | {r['alive_endc']:.2f} | "
            f"{r['tech']:.1f} | {r['bld']:.1f} | {r['elim_lt60_pct']:.1f}% | "
            f"{r['elim_mid_pct']:.1f}% | {r['elim_late_pct']:.1f}% | {r['elim_turn']:.1f} |"
        )
    lines.extend(
        [
            "",
            "## Manual Triage Note",
            "",
            "_Descriptive ranking for manual triage only (`#1160`): target selection requires "
            "two independent censuses plus pre-stint goal-reach, human-history, and kit-use triage. "
            "For a census assembled from disjoint dispatches, verify matching commits and settings "
            "before using the pooled results to select a target._",
        ]
    )
    if paired:
        cov_label = "verified expected seeds" if paired.get("coverage_verified") else "partial / unverified seed coverage"
        lines.extend(
            [
                "",
                f"## Paired Candidate Check ({paired['faction']})",
                "",
                f"- **Paired games:** `{paired['scored_games']}/{paired['paired_games']}` scored "
                f"({cov_label}; panics: base `{paired['base_panics']}`, cand `{paired['cand_panics']}`)",
                f"- **WR:** `{paired['base_wins']}/{paired['seats']} ({paired['base_wr']:.2f}%)` -> "
                f"`{paired['cand_wins']}/{paired['seats']} ({paired['cand_wr']:.2f}%)` "
                f"(**`{paired['delta_pp']:+.2f} pp`**, flips `+{paired['gained']}/-{paired['lost']}`, "
                f"exact McNemar `p = {paired['mcnemar_p']:.4f}`)",
                f"- **Alive:** `{paired['base_alive_pct']:.1f}%` -> `{paired['cand_alive_pct']:.1f}%` "
                f"· **VP Share:** `{paired['base_vp_share']:.2f}%` -> `{paired['cand_vp_share']:.2f}%`",
                f"- **Non-{paired['faction']} lobby diffs:** `{paired['non_target_diffs']}/{paired['non_target_games']}`",
            ]
        )
    lines.append("")
    return "\n".join(lines)


def cmd_dispatch(args: argparse.Namespace) -> int:
    seed_start = args.seed_start if args.seed_start is not None else seed_start_for_block(args.seed_block)
    cmd = [
        "gh",
        "workflow",
        "run",
        "ai-bench.yml",
        "-f",
        f"candidate_ref={args.candidate_ref}",
        "-f",
        f"baseline_ref={args.baseline_ref}",
        "-f",
        f"seed_start={seed_start}",
        "-f",
        f"games_per_shard={args.games_per_shard}",
        "-f",
        f"shards={args.shards}",
        "-f",
        f"players={CENSUS_PLAYERS}",
        "-f",
        f"difficulty={args.difficulty}",
        "-f",
        "random_all_factions=true",
    ]
    print("Dispatching:", " ".join(cmd))
    if args.dry_run:
        return 0
    return subprocess.call(cmd)


def cmd_summarize(args: argparse.Namespace) -> int:
    if args.target_faction and args.prefix != "cand":
        raise SystemExit(
            "ratchet_census: --target-faction compares cand against base and cannot be combined with --prefix base"
        )
    if (args.expected_seed_start is None) != (args.expected_games is None):
        raise SystemExit(
            "ratchet_census: --expected-seed-start and --expected-games must be provided together"
        )
    try:
        expected_seeds = (
            build_expected_seeds(args.expected_seed_start, args.expected_games)
            if args.expected_seed_start is not None
            else None
        )
        cand = load_games(args.dir, args.prefix, expected_shards=args.expected_shards)
        seeds = sorted(cand.keys())
        seeds_desc = f"{seeds[0]}..{seeds[-1]} ({len(seeds)} games)" if seeds else "none"
        rows, meta = summarize_single(cand, expected_seeds=expected_seeds)
        paired = None
        if args.target_faction:
            base = load_games(args.dir, "base", expected_shards=args.expected_shards)
            paired = paired_target_report(base, cand, args.target_faction, expected_seeds=expected_seeds)
    except ValueError as exc:
        raise SystemExit(f"ratchet_census: {exc}") from exc

    active = {s.strip() for s in args.active.split(",") if s.strip()}
    cooldown = {s.strip() for s in args.cooldown.split(",") if s.strip()}
    md = render_markdown(
        rows=rows,
        title=args.title,
        run_id=args.run_id,
        commit=args.commit,
        seeds_desc=seeds_desc,
        active=active,
        cooldown=cooldown,
        paired=paired,
        meta=meta,
        pooled_dirs=len(args.dir),
    )
    if args.out:
        Path(args.out).parent.mkdir(parents=True, exist_ok=True)
        Path(args.out).write_text(md, encoding="utf-8")
    else:
        print(md)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_disp = sub.add_parser("dispatch", help="Dispatch six-player random all-faction games via ai-bench.yml")
    p_disp.add_argument("--candidate-ref", default="master")
    p_disp.add_argument("--baseline-ref", default="master")
    p_disp.add_argument("--seed-block", type=int, default=0)
    p_disp.add_argument("--seed-start", type=int, default=None)
    p_disp.add_argument("--games-per-shard", type=int, default=100)
    p_disp.add_argument("--shards", type=int, default=16)
    p_disp.add_argument("--difficulty", default="hard")
    p_disp.add_argument("--dry-run", action="store_true")
    p_disp.set_defaults(func=cmd_dispatch)

    p_sum = sub.add_parser("summarize", help="Summarize downloaded ai-bench shard JSONs")
    p_sum.add_argument(
        "--dir",
        action="append",
        required=True,
        help="Directory with ai-bench-shard-* or cand_*.json (repeatable to pool disjoint dispatches)",
    )
    p_sum.add_argument("--prefix", default="cand", choices=["cand", "base"])
    p_sum.add_argument("--expected-shards", type=int, default=None, help="Verify shard 00..N-1 presence per --dir")
    p_sum.add_argument("--expected-seed-start", type=int, default=None, help="Verify exact seed range start")
    p_sum.add_argument("--expected-games", type=int, default=None, help="Verify exact expected game count")
    p_sum.add_argument("--target-faction", default=None, help="Run paired cand-vs-base check for this faction")
    p_sum.add_argument("--active", default="", help="Comma-separated factions currently in active stints")
    p_sum.add_argument("--cooldown", default="", help="Comma-separated factions on cooldown")
    p_sum.add_argument("--title", default="Faction AI Ratchet Census Ledger")
    p_sum.add_argument("--run-id", default=None)
    p_sum.add_argument("--commit", default=None)
    p_sum.add_argument("--out", default=None)
    p_sum.set_defaults(func=cmd_summarize)

    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
