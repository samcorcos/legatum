#!/usr/bin/env python3
"""Faction-AI Ratchet Census & Ledger helper (#1160).

Dispatches `--all-factions` Hard censuses through `.github/workflows/ai-bench.yml`
and summarizes downloaded shard JSONs into a ranked 11-faction leaderboard with
95% Wilson intervals, survival/economy/elimination triage metrics, paired
before/after checks (with exact McNemar p-values and non-target-lobby diff
verification), and next-faction selection excluding active/cooldown slots.

Standard library only.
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

# Deterministic disjoint seed blocks (10,000 seeds apart) so rolling censuses rotate cleanly.
SEED_BLOCK_BASE = 1_210_001
SEED_BLOCK_STRIDE = 100_000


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
    n = gained + lost
    if n == 0:
        return 1.0
    k = min(gained, lost)
    log2 = math.log(2.0)
    ln_n_fact = math.lgamma(n + 1)
    tail = 0.0
    for i in range(k + 1):
        tail += math.exp(ln_n_fact - math.lgamma(i + 1) - math.lgamma(n - i + 1) - n * log2)
    return min(1.0, 2.0 * tail)


def seed_start_for_block(block: int) -> int:
    if block < 0:
        raise ValueError("seed block must be >= 0")
    return SEED_BLOCK_BASE + block * SEED_BLOCK_STRIDE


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


def load_games(root: str, prefix: str) -> dict[int, dict[str, Any]]:
    files = find_shard_files(root, prefix)
    if not files:
        raise SystemExit(f"ratchet_census: no {prefix}_*.json(.gz) files found under {root}")
    games: dict[int, dict[str, Any]] = {}
    for path in files:
        data = _load_json(path)
        for game in data.get("games") or []:
            games[int(game["seed"])] = game
    return games


def _count_field(val: Any) -> int:
    if isinstance(val, list):
        return len(val)
    if isinstance(val, dict):
        return int(sum(val.values()))
    return int(val or 0)


def summarize_single(games: dict[int, dict[str, Any]]) -> list[dict[str, Any]]:
    by_fac: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for g in games.values():
        if g.get("panicked"):
            continue
        winners = set(g.get("winner_players") or [])
        turns = int(g.get("turns") or 0)
        for p in g.get("players") or []:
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
        c50 = statistics.mean((r.get("cities_at_turns") or {}).get("50", 0) for r in rows)
        c100 = statistics.mean((r.get("cities_at_turns") or {}).get("100", 0) for r in rows)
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
                "c100": c100,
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
    return out


def paired_target_report(
    base_games: dict[int, dict[str, Any]],
    cand_games: dict[int, dict[str, Any]],
    target_faction: str,
) -> dict[str, Any]:
    seeds = sorted(base_games.keys() & cand_games.keys())
    if not seeds:
        raise SystemExit("ratchet_census: no overlapping seeds between base and cand")
    seats = 0
    b_wins = c_wins = gained = lost = 0
    b_alive = c_alive = 0
    b_vp_sum = c_vp_sum = 0.0
    non_target_games = 0
    non_target_diffs = 0

    for seed in seeds:
        bg, cg = base_games[seed], cand_games[seed]
        b_players = bg.get("players") or []
        c_players = cg.get("players") or []
        b_has = any(p["faction"] == target_faction for p in b_players)
        c_has = any(p["faction"] == target_faction for p in c_players)
        if b_has != c_has:
            raise SystemExit(f"Seed {seed}: roster mismatch for {target_faction}")
        if not b_has:
            non_target_games += 1
            b_sig = (bg.get("turns"), bg.get("winner_players"), [(p["id"], p["vp"], p["cities"], p["alive"]) for p in b_players])
            c_sig = (cg.get("turns"), cg.get("winner_players"), [(p["id"], p["vp"], p["cities"], p["alive"]) for p in c_players])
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


def select_next_targets(
    rows: list[dict[str, Any]],
    active: set[str],
    cooldown: set[str],
    limit: int = 3,
) -> list[dict[str, Any]]:
    """Pick the lowest-WR factions not currently active or on cooldown."""
    eligible = [r for r in rows if r["faction"] not in active and r["faction"] not in cooldown]
    eligible.sort(key=lambda r: (r["wr"], r["alive_pct"], r["faction"]))
    return eligible[:limit]


def render_markdown(
    rows: list[dict[str, Any]],
    title: str,
    run_id: str | None,
    commit: str | None,
    seeds_desc: str,
    active: set[str],
    cooldown: set[str],
    paired: dict[str, Any] | None = None,
) -> str:
    top_wr = rows[0]["wr"] if rows else 0.0
    bot_wr = rows[-1]["wr"] if rows else 0.0
    ratio = (top_wr / bot_wr) if bot_wr > 0 else float("inf")
    lines = [
        f"# {title}",
        "",
        f"- **Run ID:** `{run_id or 'local'}` · **Commit:** `{commit or 'unknown'}` · **Seeds:** `{seeds_desc}`",
        f"- **Best / Worst WR ratio:** `{top_wr:.2f}% / {bot_wr:.2f}% = {ratio:.2f}x` (Pillar 8 target `<= 1.50x`)",
        f"- **Active slots:** `{', '.join(sorted(active)) or 'none'}` · **Cooldown:** `{', '.join(sorted(cooldown)) or 'none'}`",
        "",
        "| Rank | Faction | Seats | WR% (95% Wilson) | Alive% | WR\\|Alv | VP | C50 | C100 | EndC | AlvEndC | Tech | Bld | <T60% | T60-159% | >=T160% | ElimT |",
        "|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for idx, r in enumerate(rows, 1):
        lines.append(
            f"| {idx} | {r['faction']} | {r['n']} | "
            f"{r['wr']:.2f}% [{r['ci_lo']:.1f}, {r['ci_hi']:.1f}] | "
            f"{r['alive_pct']:.1f}% | {r['wr_alive']:.1f}% | {r['vp']:.2f} | "
            f"{r['c50']:.2f} | {r['c100']:.2f} | {r['endc']:.2f} | {r['alive_endc']:.2f} | "
            f"{r['tech']:.1f} | {r['bld']:.1f} | {r['elim_lt60_pct']:.1f}% | "
            f"{r['elim_mid_pct']:.1f}% | {r['elim_late_pct']:.1f}% | {r['elim_turn']:.1f} |"
        )
    nxt = select_next_targets(rows, active, cooldown, limit=3)
    if nxt:
        lines.extend(["", "## Next Recommended Targets (excluding active & cooldown)", ""])
        for r in nxt:
            lines.append(
                f"- **{r['faction']}** — `{r['wr']:.2f}%` WR (`[{r['ci_lo']:.1f}%, {r['ci_hi']:.1f}%]`), "
                f"`Alive {r['alive_pct']:.1f}%`, `WR|Alive {r['wr_alive']:.1f}%`, "
                f"`EndC {r['endc']:.2f}` (`AlvEndC {r['alive_endc']:.2f}`), `Bld {r['bld']:.1f}`"
            )
    if paired:
        lines.extend(
            [
                "",
                f"## Paired Candidate Check ({paired['faction']})",
                "",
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
        "players=8",
        "-f",
        f"difficulty={args.difficulty}",
        "-f",
        "all_factions=true",
    ]
    print("Dispatching:", " ".join(cmd))
    if args.dry_run:
        return 0
    return subprocess.call(cmd)


def cmd_summarize(args: argparse.Namespace) -> int:
    cand = load_games(args.dir, args.prefix)
    seeds = sorted(cand.keys())
    seeds_desc = f"{seeds[0]}..{seeds[-1]} ({len(seeds)} games)" if seeds else "none"
    rows = summarize_single(cand)
    paired = None
    if args.target_faction:
        base = load_games(args.dir, "base")
        paired = paired_target_report(base, cand, args.target_faction)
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

    p_disp = sub.add_parser("dispatch", help="Dispatch an --all-factions census via ai-bench.yml")
    p_disp.add_argument("--candidate-ref", default="master")
    p_disp.add_argument("--baseline-ref", default="master")
    p_disp.add_argument("--seed-block", type=int, default=0)
    p_disp.add_argument("--seed-start", type=int, default=None)
    p_disp.add_argument("--games-per-shard", type=int, default=88)
    p_disp.add_argument("--shards", type=int, default=12)
    p_disp.add_argument("--difficulty", default="hard")
    p_disp.add_argument("--dry-run", action="store_true")
    p_disp.set_defaults(func=cmd_dispatch)

    p_sum = sub.add_parser("summarize", help="Summarize downloaded ai-bench shard JSONs")
    p_sum.add_argument("--dir", required=True, help="Directory with ai-bench-shard-* or cand_*.json")
    p_sum.add_argument("--prefix", default="cand", choices=["cand", "base"])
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
