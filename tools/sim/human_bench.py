#!/usr/bin/env python3
"""Human-Playtest Checkpoint & Proxy-vs-Hard Benchmark Runner and Reporter (#1104).

Complements 6p Hard FFA benchmarks by evaluating Hard AI against:
  1. Proxy-vs-Hard lobbies (`legatum-sim --proxy ... --difficulty hard`), reporting
     Proxy win rate, Hard stop rate, Proxy survival rate, median win turns, and
     paired baseline-vs-candidate deltas with exact two-sided McNemar p-values.
  2. Curated human-playtest mid-game checkpoint scenarios
     (`tools/sim/fixtures/human-checkpoints.json`) via `legatum-sim scenario`,
     reporting per-checkpoint and per-category Hard hold/win rates and paired deltas.

Subcommands:
  run     Execute legatum-sim for proxy and/or checkpoints and write summary.json + report.md.
  report  Generate report.md (and optional summary.json) from existing legatum-sim JSON outputs.
"""

from __future__ import annotations

import argparse
import glob
import json
import math
import os
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent.parent
DEFAULT_MANIFEST = SCRIPT_DIR / "fixtures" / "human-checkpoints.json"

sys.path.insert(0, str(SCRIPT_DIR))
from summarize_matrix import mcnemar_two_sided_p  # noqa: E402


def wilson_ci95(wins: int, n: int) -> tuple[float, float]:
    """95% Wilson score interval as (lo, hi) in [0, 1]."""
    if n <= 0:
        return (0.0, 0.0)
    z = 1.959964
    p = wins / n
    den = 1.0 + z * z / n
    center = (p + z * z / (2.0 * n)) / den
    radius = z * math.sqrt(max(0.0, p * (1.0 - p) / n + z * z / (4.0 * n * n))) / den
    return (max(0.0, center - radius), min(1.0, center + radius))


def median_or_none(values: list[float | int]) -> float | None:
    return float(statistics.median(values)) if values else None


def load_manifest(
    path: Path,
    *,
    smoke_only: bool = False,
    category: str | None = None,
    split: str | None = None,
    ids: list[str] | None = None,
) -> dict[str, Any]:
    data = json.loads(path.read_text(encoding="utf-8"))
    checkpoints = list(data.get("checkpoints", []))
    if smoke_only:
        checkpoints = [c for c in checkpoints if c.get("smoke")]
    if category:
        checkpoints = [c for c in checkpoints if c.get("category") == category]
    if split:
        checkpoints = [c for c in checkpoints if c.get("split") == split]
    if ids:
        wanted = set(ids)
        checkpoints = [c for c in checkpoints if c["id"] in wanted]
        found = {c["id"] for c in checkpoints}
        missing = sorted(wanted - found)
        if missing:
            raise ValueError(f"Unknown checkpoint id(s) in manifest: {', '.join(missing)}")
    return {
        "version": data.get("version", 1),
        "description": data.get("description", ""),
        "categories": data.get("categories", {}),
        "checkpoints": checkpoints,
    }


def load_proxy_games(path_or_dir: Path, prefix: str | None = None) -> dict[int, dict[str, Any]]:
    """Load legatum-sim proxy games from a single JSON file or a directory of JSON files."""
    if path_or_dir.is_file():
        paths = [path_or_dir]
    elif path_or_dir.is_dir():
        pattern = f"{prefix}_*.json" if prefix else "*.json"
        paths = [Path(p) for p in sorted(glob.glob(str(path_or_dir / pattern)))]
        if not paths:
            raise ValueError(f"No JSON files matching {pattern!r} in {path_or_dir}")
    else:
        raise ValueError(f"Proxy input path does not exist: {path_or_dir}")

    games: dict[int, dict[str, Any]] = {}
    for path in paths:
        payload = json.loads(path.read_text(encoding="utf-8"))
        for g in payload.get("games", []):
            seed = int(g["seed"])
            if seed in games:
                raise ValueError(f"Duplicate seed {seed} in {path.name}")
            games[seed] = g
    return games


def detect_proxy_seat(game: dict[str, Any]) -> int:
    telemetry = game.get("telemetry") or {}
    proxy_meta = telemetry.get("proxy")
    if isinstance(proxy_meta, dict) and proxy_meta.get("seat") is not None:
        return int(proxy_meta["seat"])
    players = game.get("players") or []
    proxy_players = [
        p for p in players if str(p.get("brain", "")).lower().startswith("proxy")
    ]
    if len(proxy_players) == 1:
        return int(proxy_players[0]["id"])
    raise ValueError(
        f"Seed {game.get('seed')}: unable to identify unique proxy seat "
        f"(found {len(proxy_players)} proxy brain entries)"
    )


def _is_panic(game: dict[str, Any]) -> bool:
    return bool(game.get("panic")) or str(game.get("outcome", "")).lower() == "panic"


def _winner_players(game: dict[str, Any]) -> list[int]:
    if "winner_players" in game and game["winner_players"] is not None:
        return [int(x) for x in game["winner_players"]]
    return [int(p["id"]) for p in (game.get("players") or []) if p.get("won")]


def summarize_proxy_arm(games: dict[int, dict[str, Any]]) -> dict[str, Any]:
    seeds = sorted(games)
    scored = panics = stalls = draws = 0
    proxy_wins = hard_stops = proxy_survived = 0
    proxy_win_turns: list[int] = []
    hard_win_turns: list[int] = []
    by_faction: dict[str, list[int]] = defaultdict(lambda: [0, 0, 0])  # [n, proxy_wins, hard_stops]

    for seed in seeds:
        g = games[seed]
        if _is_panic(g):
            panics += 1
            continue
        scored += 1
        proxy_seat = detect_proxy_seat(g)
        players = g.get("players") or []
        proxy_player = next((p for p in players if int(p["id"]) == proxy_seat), None)
        if proxy_player is None:
            raise ValueError(f"Seed {seed}: proxy seat {proxy_seat} not in players list")

        outcome = str(g.get("outcome", "")).lower()
        winners = _winner_players(g)
        turns = int(g.get("turns", 0))
        fac = str(proxy_player.get("faction", "Unknown"))
        by_faction[fac][0] += 1

        if bool(proxy_player.get("alive", False)):
            proxy_survived += 1

        if outcome in ("stalled", "unfinished"):
            stalls += 1
        elif outcome == "draw" or not winners:
            draws += 1
        elif proxy_seat in winners:
            proxy_wins += 1
            proxy_win_turns.append(turns)
            by_faction[fac][1] += 1
        else:
            hard_stops += 1
            hard_win_turns.append(turns)
            by_faction[fac][2] += 1

    proxy_wr = (proxy_wins / scored) if scored else 0.0
    hard_stop_rate = (hard_stops / scored) if scored else 0.0
    survival_rate = (proxy_survived / scored) if scored else 0.0

    return {
        "total_games": len(seeds),
        "scored": scored,
        "panics": panics,
        "stalls": stalls,
        "draws": draws,
        "proxy_wins": proxy_wins,
        "proxy_win_rate": proxy_wr,
        "proxy_win_ci95": list(wilson_ci95(proxy_wins, scored)),
        "hard_stops": hard_stops,
        "hard_stop_rate": hard_stop_rate,
        "hard_stop_ci95": list(wilson_ci95(hard_stops, scored)),
        "proxy_survived": proxy_survived,
        "proxy_survival_rate": survival_rate,
        "proxy_median_win_turn": median_or_none(proxy_win_turns),
        "hard_median_win_turn": median_or_none(hard_win_turns),
        "by_faction": {
            fac: {"games": v[0], "proxy_wins": v[1], "hard_stops": v[2]}
            for fac, v in sorted(by_faction.items())
        },
    }


def compare_proxy_arms(
    base_games: dict[int, dict[str, Any]],
    cand_games: dict[int, dict[str, Any]],
) -> dict[str, Any]:
    if set(base_games) != set(cand_games):
        only_b = sorted(set(base_games) - set(cand_games))
        only_c = sorted(set(cand_games) - set(base_games))
        raise ValueError(
            f"Unpaired proxy seeds: {len(only_b)} baseline-only, {len(only_c)} candidate-only"
        )
    seeds = sorted(base_games)
    if not seeds:
        raise ValueError("No proxy games found to compare")

    paired_scored = 0
    hard_gained = 0
    hard_lost = 0
    proxy_gained = 0
    proxy_lost = 0
    base_panics = 0
    cand_panics = 0

    for seed in seeds:
        bg, cg = base_games[seed], cand_games[seed]
        bp, cp = _is_panic(bg), _is_panic(cg)
        base_panics += int(bp)
        cand_panics += int(cp)
        if bp or cp:
            continue

        b_seat = detect_proxy_seat(bg)
        c_seat = detect_proxy_seat(cg)
        if b_seat != c_seat:
            raise ValueError(f"Seed {seed}: proxy seat mismatch ({b_seat} vs {c_seat})")

        b_roster = [(int(p["id"]), str(p.get("faction", ""))) for p in (bg.get("players") or [])]
        c_roster = [(int(p["id"]), str(p.get("faction", ""))) for p in (cg.get("players") or [])]
        if b_roster != c_roster:
            raise ValueError(f"Seed {seed}: roster mismatch between baseline and candidate")

        paired_scored += 1
        b_winners = _winner_players(bg)
        c_winners = _winner_players(cg)
        b_out = str(bg.get("outcome", "")).lower()
        c_out = str(cg.get("outcome", "")).lower()

        b_proxy_win = b_out not in ("stalled", "unfinished", "draw") and b_seat in b_winners
        c_proxy_win = c_out not in ("stalled", "unfinished", "draw") and c_seat in c_winners
        b_hard_stop = (
            b_out not in ("stalled", "unfinished", "draw")
            and bool(b_winners)
            and b_seat not in b_winners
        )
        c_hard_stop = (
            c_out not in ("stalled", "unfinished", "draw")
            and bool(c_winners)
            and c_seat not in c_winners
        )

        if c_hard_stop and not b_hard_stop:
            hard_gained += 1
        elif b_hard_stop and not c_hard_stop:
            hard_lost += 1

        if c_proxy_win and not b_proxy_win:
            proxy_gained += 1
        elif b_proxy_win and not c_proxy_win:
            proxy_lost += 1

    base_summary = summarize_proxy_arm(base_games)
    cand_summary = summarize_proxy_arm(cand_games)

    return {
        "seeds": [seeds[0], seeds[-1]],
        "paired_scored": paired_scored,
        "base_panics": base_panics,
        "cand_panics": cand_panics,
        "baseline": base_summary,
        "candidate": cand_summary,
        "hard_stop_delta_pp": (cand_summary["hard_stop_rate"] - base_summary["hard_stop_rate"]) * 100.0,
        "proxy_wr_delta_pp": (cand_summary["proxy_win_rate"] - base_summary["proxy_win_rate"]) * 100.0,
        "proxy_survival_delta_pp": (
            cand_summary["proxy_survival_rate"] - base_summary["proxy_survival_rate"]
        ) * 100.0,
        "hard_stop_flips": {
            "gained": hard_gained,
            "lost": hard_lost,
            "mcnemar_p": mcnemar_two_sided_p(hard_gained, hard_lost),
        },
        "proxy_win_flips": {
            "gained": proxy_gained,
            "lost": proxy_lost,
            "mcnemar_p": mcnemar_two_sided_p(proxy_gained, proxy_lost),
        },
    }


def _load_checkpoint_file(directory: Path, checkpoint_id: str) -> dict[str, Any] | None:
    path = directory / f"{checkpoint_id}-baseline.json"
    if not path.is_file():
        return None
    return json.loads(path.read_text(encoding="utf-8"))


def _is_scenario_win(run_row: dict[str, Any]) -> bool:
    return str(run_row.get("outcome", "")).lower() == "won"


def summarize_checkpoint_arm(
    directory: Path,
    manifest: dict[str, Any],
) -> dict[str, Any]:
    entries = []
    by_category: dict[str, list[dict[str, Any]]] = defaultdict(list)

    for cp in manifest["checkpoints"]:
        data = _load_checkpoint_file(directory, cp["id"])
        if data is None:
            continue
        results = data.get("results") or []
        n = len(results)
        wins = sum(1 for r in results if _is_scenario_win(r))
        scores = [float(r.get("score", 0)) for r in results]
        entry = {
            "id": cp["id"],
            "title": (data.get("scenario") or {}).get("title", cp["id"]),
            "category": cp["category"],
            "split": cp["split"],
            "runs": n,
            "wins": wins,
            "win_rate": (wins / n) if n else 0.0,
            "win_ci95": list(wilson_ci95(wins, n)),
            "mean_score": (sum(scores) / n) if n else 0.0,
        }
        entries.append(entry)
        by_category[cp["category"]].append(entry)

    category_summary = {}
    for cat, items in sorted(by_category.items()):
        category_summary[cat] = {
            "checkpoints": len(items),
            "total_runs": sum(x["runs"] for x in items),
            "mean_win_rate": sum(x["win_rate"] for x in items) / len(items),
            "mean_score": sum(x["mean_score"] for x in items) / len(items),
        }

    overall_wr = (
        sum(x["win_rate"] for x in entries) / len(entries) if entries else 0.0
    )
    return {
        "checkpoints_found": len(entries),
        "checkpoints_expected": len(manifest["checkpoints"]),
        "total_runs": sum(x["runs"] for x in entries),
        "mean_win_rate": overall_wr,
        "by_category": category_summary,
        "checkpoints": entries,
    }


def compare_checkpoint_arms(
    base_dir: Path,
    cand_dir: Path,
    manifest: dict[str, Any],
) -> dict[str, Any]:
    paired_entries = []
    by_category: dict[str, list[dict[str, Any]]] = defaultdict(list)
    total_gained = 0
    total_lost = 0
    total_paired_runs = 0

    for cp in manifest["checkpoints"]:
        base_data = _load_checkpoint_file(base_dir, cp["id"])
        cand_data = _load_checkpoint_file(cand_dir, cp["id"])
        if base_data is None and cand_data is None:
            continue
        if base_data is None or cand_data is None:
            raise ValueError(f"Checkpoint {cp['id']!r} missing in one arm")

        b_by_run = {int(r["run"]): r for r in (base_data.get("results") or [])}
        c_by_run = {int(r["run"]): r for r in (cand_data.get("results") or [])}
        common_runs = sorted(set(b_by_run) & set(c_by_run))
        if not common_runs:
            raise ValueError(f"Checkpoint {cp['id']!r}: no overlapping run indices")

        b_wins = c_wins = gained = lost = 0
        b_scores: list[float] = []
        c_scores: list[float] = []
        for r_idx in common_runs:
            br, cr = b_by_run[r_idx], c_by_run[r_idx]
            if br.get("seed") is not None and cr.get("seed") is not None:
                if str(br["seed"]) != str(cr["seed"]):
                    raise ValueError(
                        f"Checkpoint {cp['id']!r} run {r_idx}: seed mismatch "
                        f"({br['seed']} vs {cr['seed']})"
                    )
            bw = _is_scenario_win(br)
            cw = _is_scenario_win(cr)
            b_wins += int(bw)
            c_wins += int(cw)
            if cw and not bw:
                gained += 1
            elif bw and not cw:
                lost += 1
            b_scores.append(float(br.get("score", 0)))
            c_scores.append(float(cr.get("score", 0)))

        n = len(common_runs)
        total_gained += gained
        total_lost += lost
        total_paired_runs += n
        entry = {
            "id": cp["id"],
            "title": (base_data.get("scenario") or {}).get("title", cp["id"]),
            "category": cp["category"],
            "split": cp["split"],
            "runs": n,
            "base_wins": b_wins,
            "cand_wins": c_wins,
            "base_win_rate": b_wins / n,
            "cand_win_rate": c_wins / n,
            "win_delta_pp": (c_wins - b_wins) / n * 100.0,
            "base_mean_score": sum(b_scores) / n,
            "cand_mean_score": sum(c_scores) / n,
            "score_delta": (sum(c_scores) - sum(b_scores)) / n,
            "gained": gained,
            "lost": lost,
            "mcnemar_p": mcnemar_two_sided_p(gained, lost),
        }
        paired_entries.append(entry)
        by_category[cp["category"]].append(entry)

    category_summary = {}
    for cat, items in sorted(by_category.items()):
        cg = sum(x["gained"] for x in items)
        cl = sum(x["lost"] for x in items)
        category_summary[cat] = {
            "checkpoints": len(items),
            "runs": sum(x["runs"] for x in items),
            "base_mean_win_rate": sum(x["base_win_rate"] for x in items) / len(items),
            "cand_mean_win_rate": sum(x["cand_win_rate"] for x in items) / len(items),
            "win_delta_pp": sum(x["win_delta_pp"] for x in items) / len(items),
            "gained": cg,
            "lost": cl,
            "mcnemar_p": mcnemar_two_sided_p(cg, cl),
        }

    base_mean = (
        sum(x["base_win_rate"] for x in paired_entries) / len(paired_entries)
        if paired_entries
        else 0.0
    )
    cand_mean = (
        sum(x["cand_win_rate"] for x in paired_entries) / len(paired_entries)
        if paired_entries
        else 0.0
    )
    return {
        "checkpoints_paired": len(paired_entries),
        "total_paired_runs": total_paired_runs,
        "base_mean_win_rate": base_mean,
        "cand_mean_win_rate": cand_mean,
        "win_delta_pp": (cand_mean - base_mean) * 100.0,
        "flips": {
            "gained": total_gained,
            "lost": total_lost,
            "mcnemar_p": mcnemar_two_sided_p(total_gained, total_lost),
        },
        "by_category": category_summary,
        "checkpoints": paired_entries,
    }


def _fmt_turn(val: float | None) -> str:
    return f"T{val:g}" if val is not None else "—"


def _fmt_pct_ci(rate: float, ci: list[float]) -> str:
    return f"{rate * 100:.1f}% ({ci[0] * 100:.1f}–{ci[1] * 100:.1f}%)"


def render_markdown(
    report: dict[str, Any],
    *,
    baseline_label: str = "baseline",
    candidate_label: str | None = None,
) -> str:
    lines = ["# Human-Playtest & Proxy-vs-Hard Benchmark Report", ""]
    if candidate_label:
        lines.append(f"- **Baseline:** `{baseline_label}`")
        lines.append(f"- **Candidate:** `{candidate_label}`")
    else:
        lines.append(f"- **Arm:** `{baseline_label}`")
    lines.append("")

    proxy = report.get("proxy")
    if proxy:
        lines.extend(["## 1. Proxy-vs-Hard Benchmark", ""])
        if "baseline" in proxy and "candidate" in proxy:
            b, c = proxy["baseline"], proxy["candidate"]
            hf = proxy["hard_stop_flips"]
            lines.extend([
                f"Paired games: `{proxy['paired_scored']}` scored "
                f"(seeds `{proxy['seeds'][0]}..{proxy['seeds'][1]}`, "
                f"panics: base `{proxy['base_panics']}`, cand `{proxy['cand_panics']}`). "
                "Higher **Hard stop rate** and lower **Proxy win rate** favor Hard AI.",
                "",
                "| Metric | Baseline | Candidate | Delta |",
                "|---|---:|---:|---:|",
                f"| **Hard stop rate** | {b['hard_stops']}/{b['scored']} ({_fmt_pct_ci(b['hard_stop_rate'], b['hard_stop_ci95'])}) | "
                f"{c['hard_stops']}/{c['scored']} ({_fmt_pct_ci(c['hard_stop_rate'], c['hard_stop_ci95'])}) | "
                f"**{proxy['hard_stop_delta_pp']:+.1f} pp** |",
                f"| **Proxy win rate** | {b['proxy_wins']}/{b['scored']} ({_fmt_pct_ci(b['proxy_win_rate'], b['proxy_win_ci95'])}) | "
                f"{c['proxy_wins']}/{c['scored']} ({_fmt_pct_ci(c['proxy_win_rate'], c['proxy_win_ci95'])}) | "
                f"{proxy['proxy_wr_delta_pp']:+.1f} pp |",
                f"| **Hard stop flips (McNemar)** | — | +{hf['gained']} / -{hf['lost']} | `p = {hf['mcnemar_p']:.4f}` |",
                f"| **Proxy survival rate** | {b['proxy_survived']}/{b['scored']} ({b['proxy_survival_rate'] * 100:.1f}%) | "
                f"{c['proxy_survived']}/{c['scored']} ({c['proxy_survival_rate'] * 100:.1f}%) | "
                f"{proxy['proxy_survival_delta_pp']:+.1f} pp |",
                f"| **Median win turn (Proxy / Hard)** | {_fmt_turn(b['proxy_median_win_turn'])} / {_fmt_turn(b['hard_median_win_turn'])} | "
                f"{_fmt_turn(c['proxy_median_win_turn'])} / {_fmt_turn(c['hard_median_win_turn'])} | — |",
                f"| **Stalls / Draws** | {b['stalls']} / {b['draws']} | {c['stalls']} / {c['draws']} | — |",
                "",
            ])
        else:
            lines.extend([
                f"Games: `{proxy['scored']}` scored / `{proxy['total_games']}` total (panics: `{proxy['panics']}`).",
                "",
                "| Metric | Value |",
                "|---|---:|",
                f"| **Hard stop rate** | {proxy['hard_stops']}/{proxy['scored']} ({_fmt_pct_ci(proxy['hard_stop_rate'], proxy['hard_stop_ci95'])}) |",
                f"| **Proxy win rate** | {proxy['proxy_wins']}/{proxy['scored']} ({_fmt_pct_ci(proxy['proxy_win_rate'], proxy['proxy_win_ci95'])}) |",
                f"| **Proxy survival rate** | {proxy['proxy_survived']}/{proxy['scored']} ({proxy['proxy_survival_rate'] * 100:.1f}%) |",
                f"| **Median win turn (Proxy / Hard)** | {_fmt_turn(proxy['proxy_median_win_turn'])} / {_fmt_turn(proxy['hard_median_win_turn'])} |",
                f"| **Stalls / Draws** | {proxy['stalls']} / {proxy['draws']} |",
                "",
            ])

    ck = report.get("checkpoints")
    if ck:
        lines.extend(["## 2. Human-Playtest Checkpoint Suite", ""])
        if "checkpoints_paired" in ck:
            flips = ck["flips"]
            lines.extend([
                f"Paired checkpoints: `{ck['checkpoints_paired']}` ({ck['total_paired_runs']} paired runs). "
                f"Unweighted mean hold/win rate: **{ck['base_mean_win_rate'] * 100:.1f}% → {ck['cand_mean_win_rate'] * 100:.1f}%** "
                f"(**{ck['win_delta_pp']:+.1f} pp**, flips `+{flips['gained']} / -{flips['lost']}`, McNemar `p = {flips['mcnemar_p']:.4f}`).",
                "",
                "| Category | Checkpoints | Base WR | Cand WR | Delta | Flips (McNemar) |",
                "|---|---:|---:|---:|---:|---:|",
            ])
            for cat, row in ck["by_category"].items():
                lines.append(
                    f"| `{cat}` | {row['checkpoints']} | {row['base_mean_win_rate'] * 100:.1f}% | "
                    f"{row['cand_mean_win_rate'] * 100:.1f}% | {row['win_delta_pp']:+.1f} pp | "
                    f"+{row['gained']}/-{row['lost']} (`p={row['mcnemar_p']:.3f}`) |"
                )
            lines.extend([
                "",
                "| Checkpoint | Category | Split | Runs | Base WR | Cand WR | Δ WR | Δ Score |",
                "|---|---|---|---:|---:|---:|---:|---:|",
            ])
            for item in ck["checkpoints"]:
                lines.append(
                    f"| `{item['id']}` | `{item['category']}` | `{item['split']}` | {item['runs']} | "
                    f"{item['base_win_rate'] * 100:.1f}% | {item['cand_win_rate'] * 100:.1f}% | "
                    f"{item['win_delta_pp']:+.1f} pp | {item['score_delta']:+.1f} |"
                )
            lines.append("")
        else:
            lines.extend([
                f"Checkpoints: `{ck['checkpoints_found']}/{ck['checkpoints_expected']}` "
                f"({ck['total_runs']} runs). Unweighted mean hold/win rate: **{ck['mean_win_rate'] * 100:.1f}%**.",
                "",
                "| Category | Checkpoints | Runs | Mean WR | Mean Score |",
                "|---|---:|---:|---:|---:|",
            ])
            for cat, row in ck["by_category"].items():
                lines.append(
                    f"| `{cat}` | {row['checkpoints']} | {row['total_runs']} | "
                    f"{row['mean_win_rate'] * 100:.1f}% | {row['mean_score']:.0f} |"
                )
            lines.extend([
                "",
                "| Checkpoint | Category | Split | Runs | Win/Hold Rate | Mean Score |",
                "|---|---|---|---:|---:|---:|",
            ])
            for item in ck["checkpoints"]:
                lines.append(
                    f"| `{item['id']}` | `{item['category']}` | `{item['split']}` | {item['runs']} | "
                    f"{item['wins']}/{item['runs']} ({item['win_rate'] * 100:.1f}%) | {item['mean_score']:.0f} |"
                )
            lines.append("")

    return "\n".join(lines)


def resolve_sim_bin(explicit: str | None) -> Path:
    if explicit:
        path = Path(explicit)
        if not path.is_file():
            raise FileNotFoundError(f"legatum-sim binary not found: {path}")
        return path
    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", str(REPO_ROOT / "target")))
    candidate = target_dir / "release" / "legatum-sim"
    if candidate.is_file():
        return candidate
    raise FileNotFoundError(
        f"legatum-sim binary not found at {candidate}. Build with "
        "`cargo build --release -p legatum-sim --bin legatum-sim` or pass --sim-bin."
    )


def _run_proxy_arm(
    sim_bin: Path,
    out_dir: Path,
    *,
    label: str,
    proxy_version: int,
    games: int,
    seed: int,
    threads: int | None,
    ai_params: Path | None,
) -> Path:
    out_dir.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(sim_bin),
        "--proxy", "0",
        "--rotate-proxy",
        "--proxy-version", str(proxy_version),
        "--difficulty", "hard",
        "--players", "8",
        "--games", str(games),
        "--seed", str(seed),
        "--out-dir", str(out_dir),
        "--label", label,
    ]
    if threads is not None:
        cmd.extend(["--threads", str(threads)])
    if ai_params is not None:
        cmd.extend(["--ai-params", str(ai_params)])
    subprocess.run(cmd, cwd=str(REPO_ROOT), check=True)
    matches = sorted(out_dir.glob(f"*{label}.json"))
    if not matches:
        raise FileNotFoundError(f"Expected legatum-sim JSON output for label {label!r} in {out_dir}")
    return matches[-1]


def _run_checkpoints_arm(
    sim_bin: Path,
    out_dir: Path,
    manifest: dict[str, Any],
    *,
    runs: int,
    threads: int | None,
    ai_params: Path | None,
) -> Path:
    out_dir.mkdir(parents=True, exist_ok=True)
    for cp in manifest["checkpoints"]:
        scenario_path = REPO_ROOT / cp["path"]
        cmd = [
            str(sim_bin),
            "scenario",
            str(scenario_path),
            "--runs", str(runs),
            "--difficulty", "hard",
            "--out", str(out_dir),
        ]
        if threads is not None:
            cmd.extend(["--threads", str(threads)])
        if ai_params is not None:
            cmd.extend(["--ai-params", str(ai_params)])
        subprocess.run(cmd, cwd=str(REPO_ROOT), check=True)
    return out_dir


def cmd_run(args: argparse.Namespace) -> int:
    manifest = load_manifest(
        Path(args.manifest),
        smoke_only=args.smoke,
        category=args.category,
        split=args.split,
        ids=args.ids.split(",") if args.ids else None,
    )
    proxy_games = 2 if (args.smoke and args.proxy_games is None) else (args.proxy_games or 16)
    cp_runs = 2 if (args.smoke and args.runs is None) else (args.runs or 16)

    paired = bool(args.cand_bin or args.cand_params)
    base_bin = resolve_sim_bin(args.base_bin or args.sim_bin)
    cand_bin = resolve_sim_bin(args.cand_bin or args.base_bin or args.sim_bin) if paired else None
    base_params = Path(args.base_params) if args.base_params else None
    cand_params = Path(args.cand_params) if args.cand_params else None

    out_root = Path(args.out)
    out_root.mkdir(parents=True, exist_ok=True)
    report: dict[str, Any] = {}

    if args.mode in ("all", "proxy"):
        base_proxy_json = _run_proxy_arm(
            base_bin,
            out_root / "proxy" / "base",
            label="base-proxy",
            proxy_version=args.proxy_version,
            games=proxy_games,
            seed=args.seed,
            threads=args.threads,
            ai_params=base_params,
        )
        base_games = load_proxy_games(base_proxy_json)
        if paired and cand_bin is not None:
            cand_proxy_json = _run_proxy_arm(
                cand_bin,
                out_root / "proxy" / "cand",
                label="cand-proxy",
                proxy_version=args.proxy_version,
                games=proxy_games,
                seed=args.seed,
                threads=args.threads,
                ai_params=cand_params,
            )
            report["proxy"] = compare_proxy_arms(base_games, load_proxy_games(cand_proxy_json))
        else:
            report["proxy"] = summarize_proxy_arm(base_games)

    if args.mode in ("all", "checkpoints"):
        base_cp_dir = _run_checkpoints_arm(
            base_bin,
            out_root / "checkpoints" / "base",
            manifest,
            runs=cp_runs,
            threads=args.threads,
            ai_params=base_params,
        )
        if paired and cand_bin is not None:
            cand_cp_dir = _run_checkpoints_arm(
                cand_bin,
                out_root / "checkpoints" / "cand",
                manifest,
                runs=cp_runs,
                threads=args.threads,
                ai_params=cand_params,
            )
            report["checkpoints"] = compare_checkpoint_arms(base_cp_dir, cand_cp_dir, manifest)
        else:
            report["checkpoints"] = summarize_checkpoint_arm(base_cp_dir, manifest)

    md = render_markdown(
        report,
        baseline_label=args.baseline_label,
        candidate_label=args.candidate_label if paired else None,
    )
    (out_root / "summary.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (out_root / "report.md").write_text(md + "\n", encoding="utf-8")
    sys.stdout.write(md + "\n")
    return 0


def cmd_report(args: argparse.Namespace) -> int:
    if not args.proxy_base and not args.checkpoints_base:
        raise SystemExit("Provide at least one of --proxy-base or --checkpoints-base")

    manifest = load_manifest(
        Path(args.manifest),
        smoke_only=args.smoke,
        category=args.category,
        split=args.split,
        ids=args.ids.split(",") if args.ids else None,
    )
    report: dict[str, Any] = {}
    paired = bool(args.proxy_cand or args.checkpoints_cand)

    if args.proxy_base:
        base_games = load_proxy_games(Path(args.proxy_base), prefix=args.proxy_base_prefix)
        if args.proxy_cand:
            cand_games = load_proxy_games(Path(args.proxy_cand), prefix=args.proxy_cand_prefix)
            report["proxy"] = compare_proxy_arms(base_games, cand_games)
        else:
            report["proxy"] = summarize_proxy_arm(base_games)

    if args.checkpoints_base:
        base_dir = Path(args.checkpoints_base)
        if args.checkpoints_cand:
            report["checkpoints"] = compare_checkpoint_arms(
                base_dir, Path(args.checkpoints_cand), manifest
            )
        else:
            report["checkpoints"] = summarize_checkpoint_arm(base_dir, manifest)

    md = render_markdown(
        report,
        baseline_label=args.baseline_label,
        candidate_label=args.candidate_label if paired else None,
    )
    if args.json:
        Path(args.json).parent.mkdir(parents=True, exist_ok=True)
        Path(args.json).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if args.md:
        Path(args.md).parent.mkdir(parents=True, exist_ok=True)
        Path(args.md).write_text(md + "\n", encoding="utf-8")
    sys.stdout.write(md + "\n")
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    sub = parser.add_subparsers(dest="command", required=True)

    def add_common_filters(p: argparse.ArgumentParser) -> None:
        p.add_argument("--manifest", default=str(DEFAULT_MANIFEST), help="Checkpoint manifest JSON")
        p.add_argument("--smoke", action="store_true", help="Run smoke subset (2 proxy games, 2 runs on smoke checkpoints)")
        p.add_argument("--category", choices=["stop_leader", "defense", "timing_push"], default=None)
        p.add_argument("--split", choices=["train", "held_out"], default=None)
        p.add_argument("--ids", default=None, help="Comma-separated checkpoint IDs to include")
        p.add_argument("--baseline-label", default="baseline")
        p.add_argument("--candidate-label", default="candidate")

    p_run = sub.add_parser("run", help="Run legatum-sim proxy and/or checkpoints and emit report")
    add_common_filters(p_run)
    p_run.add_argument("--mode", choices=["all", "proxy", "checkpoints"], default="all")
    p_run.add_argument("--out", required=True, help="Output directory for raw runs, summary.json, and report.md")
    p_run.add_argument("--sim-bin", default=None, help="Path to legatum-sim binary (single-arm or default base)")
    p_run.add_argument("--base-bin", default=None, help="Baseline legatum-sim binary")
    p_run.add_argument("--cand-bin", default=None, help="Candidate legatum-sim binary (enables paired mode)")
    p_run.add_argument("--base-params", default=None, help="Optional --ai-params JSON for baseline arm")
    p_run.add_argument("--cand-params", default=None, help="Optional --ai-params JSON for candidate arm (enables paired mode)")
    p_run.add_argument("--proxy-version", type=int, default=7, choices=[2, 4, 5, 6, 7])
    p_run.add_argument("--proxy-games", type=int, default=None, help="Proxy-vs-Hard games (default 16, or 2 with --smoke)")
    p_run.add_argument("--runs", type=int, default=None, help="Runs per checkpoint scenario (default 16, or 2 with --smoke)")
    p_run.add_argument("--seed", type=int, default=1, help="Starting seed for Proxy-vs-Hard games")
    p_run.add_argument("--threads", type=int, default=None, help="Worker threads passed to legatum-sim")
    p_run.set_defaults(func=cmd_run)

    p_rep = sub.add_parser("report", help="Summarize existing legatum-sim proxy and/or checkpoint outputs")
    add_common_filters(p_rep)
    p_rep.add_argument("--proxy-base", default=None, help="Baseline proxy JSON file or directory of shards")
    p_rep.add_argument("--proxy-cand", default=None, help="Candidate proxy JSON file or directory of shards")
    p_rep.add_argument("--proxy-base-prefix", default=None, help="Shard filename prefix when --proxy-base is a dir")
    p_rep.add_argument("--proxy-cand-prefix", default=None, help="Shard filename prefix when --proxy-cand is a dir")
    p_rep.add_argument("--checkpoints-base", default=None, help="Directory of baseline <id>-baseline.json files")
    p_rep.add_argument("--checkpoints-cand", default=None, help="Directory of candidate <id>-baseline.json files")
    p_rep.add_argument("--json", default=None, help="Optional path to write summary JSON")
    p_rep.add_argument("--md", default=None, help="Optional path to write Markdown report")
    p_rep.set_defaults(func=cmd_report)

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return int(args.func(args))


if __name__ == "__main__":
    sys.exit(main())
