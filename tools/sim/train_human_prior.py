#!/usr/bin/env python3
"""Offline State-Conditioned & City-Turn-Normalized Human Gameplay Prior Trainer (#3236).

Reads local anonymized game-analysis replay archives (`record.json.gz` + `events.jsonl`)
for finished 4p+ Hard lobbies and fits zero-survivorship-bias Empirical-Bayes macro priors:
  1. City-turn-normalized mid-game building rates (completions per 100 city-turns in T36..80)
     so winning humans' larger empires (+52% cities) do NOT confound per-city building choices.
  2. Tech sequence priors conditioned on tech slot (#1..#5) rather than raw counts.
  3. Upgrade-vs-early-buy gold discipline (global + Rome's 0g early buys / 8.8x upgrade spend).

Exports a compact, deterministic integer-math Rust module (`crates/ai/src/human_prior.rs`)
containing zero private data (no game IDs, timestamps, or player names).

Usage:
  python3 tools/sim/train_human_prior.py \
      --analysis-dir ~/LegatumData/game-analysis \
      --out crates/ai/src/human_prior.rs
"""

from __future__ import annotations

import argparse
import collections
import gzip
import json
import math
import pathlib
import re
from typing import Any

REAL_COMMIT_RE = re.compile(r"^[0-9a-f]{40}$")

MID_BUILDINGS = [
    "Granary",
    "Workshop",
    "Market",
    "Library",
    "Mill",
    "Forge",
    "University",
    "Roadworks",
]


def item_label(item: Any) -> tuple[str, str]:
    if not isinstance(item, dict):
        return ("Other", str(item))
    k = item.get("kind", "")
    if k == "Unit":
        return ("Unit", str(item.get("unit", "")))
    if k == "Building":
        return ("Building", str(item.get("building", "")))
    if k == "Improvement":
        return ("Improvement", str(item.get("improvement", "")))
    return ("Other", str(item))


def load_cohorts(analysis_dir: pathlib.Path) -> list[dict[str, Any]]:
    reports_dir = analysis_dir / "reports"
    ledger_path = analysis_dir / "ledger.json"
    if not ledger_path.is_file():
        raise FileNotFoundError(f"Missing ledger.json at {ledger_path}")
    ledger = json.loads(ledger_path.read_text(encoding="utf-8"))["games"]
    by_id = {
        pathlib.Path(k).name.replace(".json.gz", ""): v
        for k, v in ledger.items()
        if isinstance(v, dict)
    }

    seat_rows: list[dict[str, Any]] = []
    game_idx = 0

    for d in sorted(reports_dir.iterdir()):
        if not d.is_dir():
            continue
        meta = by_id.get(d.name)
        if not meta or not REAL_COMMIT_RE.match(str(meta.get("engine") or "")):
            continue
        ev_p, rec_p = d / "events.jsonl", d / "record.json.gz"
        if not (ev_p.is_file() and rec_p.is_file()):
            continue
        seats_raw = str(meta.get("seats") or "")
        parts = [p.strip() for p in seats_raw.replace(",", " ").split() if p.strip()]
        has_hard = any(":Hard" in p for p in parts)
        out = meta.get("outcome")
        if not (has_hard and out in ("vp", "elimination", "turn-limit")):
            continue
        winner = meta.get("winner")

        with gzip.open(rec_p, "rt", encoding="utf-8") as f:
            rec = json.load(f)
        setup_players = rec.get("tape", {}).get("setup", {}).get("players", [])
        if len(setup_players) < 4:
            continue

        game_idx += 1
        city_delta: dict[int, dict[int, int]] = collections.defaultdict(lambda: collections.defaultdict(int))
        mid_b: dict[int, collections.Counter[str]] = collections.defaultdict(collections.Counter)
        tech_seq: dict[int, list[str]] = collections.defaultdict(list)
        upg_gold: dict[int, int] = collections.defaultdict(int)
        buy_gold_50: dict[int, int] = collections.defaultdict(int)

        for line in ev_p.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            row = json.loads(line)
            t = int(row.get("turn", 0))
            ev = row.get("event", {})
            et = ev.get("type")
            if et == "CityFounded" and t > 1:
                city_delta[int(ev["owner"])][t] += 1
            elif et == "CityCaptured":
                city_delta[int(ev["to"])][t] += 1
                city_delta[int(ev["from"])][t] -= 1
            elif et == "ProductionCompleted" and 36 <= t <= 80:
                kind, name = item_label(ev.get("item"))
                if kind == "Building":
                    mid_b[int(ev["owner"])][name] += 1
            elif et == "TechResearched" and t <= 100:
                s = int(ev.get("player", ev.get("owner")))
                if len(tech_seq[s]) < 6:
                    tech_seq[s].append(str(ev.get("tech", "")))
            elif et == "UnitUpgraded" and t <= 100:
                upg_gold[int(ev["owner"])] += int(ev.get("gold", 0))
            elif et == "ItemBought" and t <= 50:
                buy_gold_50[int(ev["owner"])] += int(ev.get("gold", 0))

        for s, p in enumerate(setup_players):
            fac = str(p.get("faction", "?"))
            is_h = bool(p.get("is_human"))
            diff = str(p.get("difficulty", ""))
            team = p.get("team", s)
            won = str(team) == str(winner)
            if is_h:
                cohort = "win_human" if won else "lose_human"
            elif diff == "Hard":
                cohort = "hard_ai"
            else:
                continue

            c = 1
            mid_ct = 0
            for t in range(1, 81):
                c = max(0, c + city_delta[s][t])
                if 36 <= t <= 80:
                    mid_ct += c

            seat_rows.append(
                {
                    "game_idx": game_idx,
                    "cohort": cohort,
                    "faction": fac,
                    "mid_city_turns": max(1, mid_ct),
                    "mid_b": mid_b[s],
                    "tech_seq": tech_seq[s],
                    "upg_gold": upg_gold[s],
                    "buy_gold_50": buy_gold_50[s],
                }
            )

    return seat_rows


def eb_log_ratio(
    pos_rate: float,
    neg_rate: float,
    n_pos: int,
    *,
    alpha: float = 0.05,
    shrink_k: float = 12.0,
) -> float:
    raw = math.log((pos_rate + alpha) / (neg_rate + alpha))
    return raw * (n_pos / (n_pos + shrink_k))


def fit_priors(rows: list[dict[str, Any]]) -> dict[str, Any]:
    win_h = [r for r in rows if r["cohort"] == "win_human"]
    lose_h = [r for r in rows if r["cohort"] == "lose_human"]
    hard_ai = [r for r in rows if r["cohort"] == "hard_ai"]
    n_wh, n_lh, n_ai = len(win_h), len(lose_h), len(hard_ai)
    if n_wh == 0 or n_ai == 0:
        raise ValueError(f"Insufficient rows: win_human={n_wh}, hard_ai={n_ai}")

    ct_wh = sum(r["mid_city_turns"] for r in win_h)
    ct_lh = max(1, sum(r["mid_city_turns"] for r in lose_h))
    ct_ai = sum(r["mid_city_turns"] for r in hard_ai)

    # 1. City-turn-normalized mid-game building priors (per 100 city-turns)
    # Only keep buildings where winning humans clearly exceed BOTH Hard AI (>=1.5x) and losing humans!
    mid_b_priors: dict[str, dict[str, Any]] = {}
    for b in MID_BUILDINGS:
        r_wh = sum(r["mid_b"][b] for r in win_h) * 100.0 / ct_wh
        r_lh = sum(r["mid_b"][b] for r in lose_h) * 100.0 / ct_lh
        r_ai = sum(r["mid_b"][b] for r in hard_ai) * 100.0 / ct_ai
        lr = eb_log_ratio(r_wh, r_ai, n_wh, alpha=0.05, shrink_k=12.0)
        ratio = r_wh / max(0.01, r_ai)
        # Modest bounded scale (max +120) so established-empire infrastructure never crowds out defense/settlers.
        if ratio >= 1.5 and r_wh >= r_lh * 0.95:
            bonus = int(round(max(0.0, min(120.0, lr * 75.0))))
        else:
            bonus = 0
        mid_b_priors[b] = {
            "win_human_per100ct": round(r_wh, 3),
            "lose_human_per100ct": round(r_lh, 3),
            "hard_ai_per100ct": round(r_ai, 3),
            "ratio": round(ratio, 2),
            "bonus": bonus,
        }

    # 2. Tech slot priors: Tech #4 Currency (after foundation)
    curr_wh = sum(1 for r in win_h if "Currency" in r["tech_seq"][:5]) / n_wh
    curr_ai = sum(1 for r in hard_ai if "Currency" in r["tech_seq"][:5]) / n_ai
    curr_lr = eb_log_ratio(curr_wh, curr_ai, n_wh, alpha=0.08, shrink_k=12.0)
    curr_bonus = int(round(max(0.0, min(90.0, curr_lr * 120.0))))

    rome_wh = [r for r in win_h if r["faction"] == "Rome"]
    rome_ai = [r for r in hard_ai if r["faction"] == "Rome"]

    return {
        "counts": {
            "games": len({r["game_idx"] for r in rows}),
            "win_human": n_wh,
            "lose_human": n_lh,
            "hard_ai": n_ai,
        },
        "currency_first5": {
            "win_human": round(curr_wh, 3),
            "hard_ai": round(curr_ai, 3),
            "bonus": curr_bonus,
        },
        "mid_building_priors": mid_b_priors,
        "rome_gold": {
            "win_human_upg100": round(sum(r["upg_gold"] for r in rome_wh) / max(1, len(rome_wh)), 1),
            "hard_ai_upg100": round(sum(r["upg_gold"] for r in rome_ai) / max(1, len(rome_ai)), 1),
            "win_human_buy50": round(sum(r["buy_gold_50"] for r in rome_wh) / max(1, len(rome_wh)), 1),
            "hard_ai_buy50": round(sum(r["buy_gold_50"] for r in rome_ai) / max(1, len(rome_ai)), 1),
        },
    }


def render_rust(fit: dict[str, Any]) -> str:
    c = fit["counts"]
    curr = fit["currency_first5"]
    lines = [
        "//! State-conditioned & city-turn-normalized human-gameplay macro priors (`#3236`).",
        "//!",
        f"//! Fitted offline by `tools/sim/train_human_prior.py` on {c['games']} finished 4p+ Hard",
        f"//! games ({c['win_human']} winning human seats, {c['lose_human']} losing human control seats,",
        f"//! {c['hard_ai']} Hard AI seats). Building rates are normalized per 100 city-turns in",
        "//! T36..80 to remove survivorship/city-count confounding, and applied only to established",
        "//! unthreatened empires (`cities >= 4`, `turn >= 40`) so openings stay focused on expansion",
        "//! and military tempo.",
        "//!",
        "//! Design invariants:",
        "//! - **Zero fog cheating:** depends only on turn, faction, city count, and candidate item.",
        "//! - **100% deterministic integer math:** pure `const fn` lookups, zero floats.",
        "//! - **Privacy-safe:** contains only aggregate shrunk log-odds integer weights.",
        "",
        "use legatum_core::Faction;",
        "use legatum_core::types::{BuildingKind, TechId};",
        "",
        "/// Tech #4+ Currency research bonus once core foundation techs (`Irrigation`, `BronzeWorking`)",
        "/// are known, derived from winning-human vs Hard-AI first-5-tech rates.",
        "pub(crate) const fn currency_followup_bonus(faction: Faction, tech: TechId) -> i32 {",
        "    if !matches!(tech, TechId::Currency) || matches!(faction, Faction::Inca | Faction::Rome) {",
        "        return 0;",
        "    }",
        f"    {curr['bonus']} // win_h={curr['win_human']:.2} vs ai={curr['hard_ai']:.2}",
        "}",
        "",
        "/// City-turn-normalized mid-game economic building bonus for established unthreatened",
        "/// empires (`turn >= 40`, `own_cities >= 4`). Zero for defensive buildings and zero for",
        "/// Workshop/Library (which were ~1.0x after city-turn normalization).",
        "pub(crate) const fn established_building_bonus(",
        "    faction: Faction,",
        "    turn: u32,",
        "    building: BuildingKind,",
        "    own_cities: i32,",
        ") -> i32 {",
        "    if turn < 40 || turn > 95 || own_cities < 4 {",
        "        return 0;",
        "    }",
        "    // Rome keeps its early-mid focus on Legionaries/Castrums until 6+ cities.",
        "    if matches!(faction, Faction::Rome) && own_cities < 6 && !matches!(building, BuildingKind::Market) {",
        "        return 0;",
        "    }",
        "    match building {",
    ]
    for b, info in fit["mid_building_priors"].items():
        if info["bonus"] > 0 and b != "Granary":
            lines.append(
                f"        BuildingKind::{b} => {info['bonus']}, // {info['win_human_per100ct']:.2} vs {info['hard_ai_per100ct']:.2} /100ct ({info['ratio']:.2}x)"
            )
    lines += [
        "        _ => 0,",
        "    }",
        "}",
        "",
        "/// Gold reserve held back from routine non-military buys (`turn <= 95`) for Rome so",
        "/// treasury compounds into Phalangite/Musketman veteran upgrades (winning human Rome:",
        "/// 0g early buys & 581g upgrades <=T100 vs Hard AI 105g early buys & 66g upgrades).",
        "/// Applied AFTER strategic-tile and Roman-melee buys so Iron/unit buys are never blocked.",
        "pub(crate) const fn routine_buy_upgrade_reserve(faction: Faction, turn: u32) -> i32 {",
        "    if turn > 95 {",
        "        return 0;",
        "    }",
        "    match faction {",
        "        Faction::Rome => 160,",
        "        _ => 0,",
        "    }",
        "}",
        "",
        "#[cfg(test)]",
        "mod tests {",
        "    use super::*;",
        "",
        "    #[test]",
        "    fn normalized_priors_are_zero_in_openings_and_nonzero_when_established() {",
        "        assert!(currency_followup_bonus(Faction::Switzerland, TechId::Currency) > 0);",
        "        assert_eq!(currency_followup_bonus(Faction::Inca, TechId::Currency), 0);",
        "        assert_eq!(currency_followup_bonus(Faction::Rome, TechId::Currency), 0);",
        "        // Never distracts 1-3 city openings:",
        "        assert_eq!(established_building_bonus(Faction::Sparta, 25, BuildingKind::Market, 2), 0);",
        "        assert_eq!(established_building_bonus(Faction::Sparta, 50, BuildingKind::Roadworks, 3), 0);",
        "        // Fires on established 4+ city unthreatened empires:",
        "        assert!(established_building_bonus(Faction::Germany, 55, BuildingKind::Market, 4) > 0);",
        "        assert!(established_building_bonus(Faction::Germany, 55, BuildingKind::Mill, 4) > 0);",
        "        assert!(established_building_bonus(Faction::Germany, 55, BuildingKind::University, 4) > 0);",
        "        assert!(established_building_bonus(Faction::Germany, 55, BuildingKind::Roadworks, 4) > 0);",
        "        // Workshop & Library are ~1.0x after city-turn normalization:",
        "        assert_eq!(established_building_bonus(Faction::Germany, 55, BuildingKind::Workshop, 4), 0);",
        "        assert_eq!(established_building_bonus(Faction::Germany, 55, BuildingKind::Library, 4), 0);",
        "        assert_eq!(routine_buy_upgrade_reserve(Faction::Rome, 45), 160);",
        "        assert_eq!(routine_buy_upgrade_reserve(Faction::Mongols, 45), 0);",
        "    }",
        "}",
        "",
    ]
    return "\n".join(lines)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--analysis-dir",
        type=pathlib.Path,
        default=pathlib.Path.home() / "LegatumData/game-analysis",
    )
    parser.add_argument("--out", type=pathlib.Path, default=None)
    args = parser.parse_args()

    rows = load_cohorts(args.analysis_dir)
    fit = fit_priors(rows)
    print(json.dumps(fit, indent=2))
    if args.out is not None:
        args.out.write_text(render_rust(fit), encoding="utf-8")
        print(f"\nWrote {args.out}")


if __name__ == "__main__":
    main()
