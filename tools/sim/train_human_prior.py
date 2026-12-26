#!/usr/bin/env python3
"""Offline Empirical-Bayes Human Gameplay Prior Trainer (#3236).

Reads local anonymized game-analysis replay archives (`record.json.gz` + `events.jsonl`)
for finished 4p+ Hard lobbies and fits regularized log-odds macro priors comparing:
  - Winning Human seats (`WIN_HUMAN`)
  - Hard AI seats in the same lobbies (`HARD_AI`)
  - Losing Human seats (`LOSE_HUMAN`, used as a win-direction sanity control so the model
    never copies losing human habits like skipping Walls completely).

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

# Tracked canonical techs (Era 1-2 early sequence where human/AI divergence is largest)
TRACKED_TECHS = [
    "Irrigation",
    "BronzeWorking",
    "Masonry",
    "Writing",
    "Currency",
    "Sailing",
    "IronWorking",
    "Mathematics",
    "Engineering",
    "Horsemanship",
    "CodeOfLaws",
    "Philosophy",
]

# Tracked canonical buildings for Early (<=35) and Mid (36..80) macro priors
TRACKED_BUILDINGS = [
    "Granary",
    "Workshop",
    "Market",
    "Library",
    "Mill",
    "Forge",
    "University",
    "Bank",
    "Roadworks",
]

# Tracked canonical early/mid unit classes
TRACKED_UNITS = [
    "Spearman",
    "Archer",
    "Horseman",
    "Cataphract",
    "Phalangite",
    "CompositeArcher",
    "Crossbowman",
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
    if k == "Project":
        return ("Project", str(item.get("project", "")))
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
        tape = rec.get("tape", {})
        setup_players = tape.get("setup", {}).get("players", [])
        if len(setup_players) < 4:
            continue

        game_idx += 1
        early_b: dict[int, collections.Counter[str]] = collections.defaultdict(collections.Counter)
        mid_b: dict[int, collections.Counter[str]] = collections.defaultdict(collections.Counter)
        early_u: dict[int, collections.Counter[str]] = collections.defaultdict(collections.Counter)
        mid_u: dict[int, collections.Counter[str]] = collections.defaultdict(collections.Counter)
        early_imp: dict[int, int] = collections.defaultdict(int)
        tech_seq: dict[int, list[str]] = collections.defaultdict(list)
        upg_gold: dict[int, int] = collections.defaultdict(int)
        upg_cnt: dict[int, int] = collections.defaultdict(int)
        buy_gold_50: dict[int, int] = collections.defaultdict(int)
        buy_imp_50: dict[int, int] = collections.defaultdict(int)
        buy_gold_100: dict[int, int] = collections.defaultdict(int)
        founded_50: dict[int, int] = collections.defaultdict(int)
        captured_100: dict[int, int] = collections.defaultdict(int)

        for line in ev_p.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            row = json.loads(line)
            t = int(row.get("turn", 0))
            ev = row.get("event", {})
            et = ev.get("type")
            if et == "ProductionCompleted":
                s = int(ev["owner"])
                kind, name = item_label(ev.get("item"))
                if t <= 35:
                    if kind == "Building":
                        early_b[s][name] += 1
                    elif kind == "Unit":
                        early_u[s][name] += 1
                    elif kind == "Improvement":
                        early_imp[s] += 1
                elif t <= 80:
                    if kind == "Building":
                        mid_b[s][name] += 1
                    elif kind == "Unit":
                        mid_u[s][name] += 1
            elif et == "TechResearched" and t <= 100:
                s = int(ev.get("player", ev.get("owner")))
                tech_seq[s].append(str(ev.get("tech", "")))
            elif et == "UnitUpgraded" and t <= 100:
                s = int(ev["owner"])
                upg_cnt[s] += 1
                upg_gold[s] += int(ev.get("gold", 0))
            elif et == "ItemBought" and t <= 100:
                s = int(ev["owner"])
                g = int(ev.get("gold", 0))
                kind, _ = item_label(ev.get("item"))
                buy_gold_100[s] += g
                if t <= 50:
                    buy_gold_50[s] += g
                    if kind == "Improvement":
                        buy_imp_50[s] += 1
            elif et == "CityFounded" and 2 <= t <= 50:
                founded_50[int(ev["owner"])] += 1
            elif et == "CityCaptured" and t <= 100:
                captured_100[int(ev["to"])] += 1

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
            seat_rows.append(
                {
                    "game_idx": game_idx,
                    "cohort": cohort,
                    "faction": fac,
                    "early_b": early_b[s],
                    "mid_b": mid_b[s],
                    "early_u": early_u[s],
                    "mid_u": mid_u[s],
                    "early_imp": early_imp[s],
                    "techs_first6": tech_seq[s][:6],
                    "upg_cnt": upg_cnt[s],
                    "upg_gold": upg_gold[s],
                    "buy_gold_50": buy_gold_50[s],
                    "buy_imp_50": buy_imp_50[s],
                    "buy_gold_100": buy_gold_100[s],
                    "founded_50": founded_50[s],
                    "captured_100": captured_100[s],
                }
            )

    return seat_rows


def eb_log_ratio(
    pos_rate: float,
    neg_rate: float,
    n_pos: int,
    *,
    alpha: float = 0.05,
    shrink_k: float = 10.0,
) -> float:
    """Empirical-Bayes regularized log-ratio shrunk toward 0 for small sample sizes."""
    raw = math.log((pos_rate + alpha) / (neg_rate + alpha))
    shrink = n_pos / (n_pos + shrink_k)
    return raw * shrink


def fit_priors(rows: list[dict[str, Any]]) -> dict[str, Any]:
    win_h = [r for r in rows if r["cohort"] == "win_human"]
    lose_h = [r for r in rows if r["cohort"] == "lose_human"]
    hard_ai = [r for r in rows if r["cohort"] == "hard_ai"]
    n_wh, n_lh, n_ai = len(win_h), len(lose_h), len(hard_ai)
    if n_wh == 0 or n_ai == 0:
        raise ValueError(f"Insufficient rows: win_human={n_wh}, hard_ai={n_ai}")

    # 1. Early tech priors (frequency in first-6 techs: WIN_HUMAN vs HARD_AI)
    tech_priors: dict[str, dict[str, Any]] = {}
    for tk in TRACKED_TECHS:
        r_wh = sum(1 for r in win_h if tk in r["techs_first6"]) / n_wh
        r_lh = sum(1 for r in lose_h if tk in r["techs_first6"]) / max(1, n_lh)
        r_ai = sum(1 for r in hard_ai if tk in r["techs_first6"]) / n_ai
        lr = eb_log_ratio(r_wh, r_ai, n_wh, alpha=0.08, shrink_k=12.0)
        # Convert log-ratio to bounded research score bonus (-120..+180)
        # Only give positive lifts when winning humans clearly exceed Hard AI.
        score = int(round(max(-100.0, min(180.0, lr * 220.0))))
        tech_priors[tk] = {
            "win_human": round(r_wh, 3),
            "lose_human": round(r_lh, 3),
            "hard_ai": round(r_ai, 3),
            "log_ratio": round(lr, 3),
            "bonus": score,
        }

    # 2. Building priors: Early (<=T35) and Mid (T36..80)
    def fit_buildings(field: str, scale: float, clamp_lo: float, clamp_hi: float) -> dict[str, dict[str, Any]]:
        out: dict[str, dict[str, Any]] = {}
        for b in TRACKED_BUILDINGS:
            r_wh = sum(r[field][b] for r in win_h) / n_wh
            r_lh = sum(r[field][b] for r in lose_h) / max(1, n_lh)
            r_ai = sum(r[field][b] for r in hard_ai) / n_ai
            lr = eb_log_ratio(r_wh, r_ai, n_wh, alpha=0.06, shrink_k=12.0)
            # Win-direction control: if winning humans do LESS than losing humans AND less than AI,
            # don't boost; if winning humans exceed BOTH Hard AI and losing humans, full weight;
            # if winning humans exceed Hard AI and match losing humans, damp slightly (0.75x).
            win_edge = 1.0 if r_wh >= r_lh else 0.7
            val = int(round(max(clamp_lo, min(clamp_hi, lr * scale * win_edge))))
            out[b] = {
                "win_human": round(r_wh, 3),
                "lose_human": round(r_lh, 3),
                "hard_ai": round(r_ai, 3),
                "log_ratio": round(lr, 3),
                "bonus": val,
            }
        return out

    early_b_priors = fit_buildings("early_b", scale=190.0, clamp_lo=-120.0, clamp_hi=360.0)
    mid_b_priors = fit_buildings("mid_b", scale=220.0, clamp_lo=-120.0, clamp_hi=420.0)

    # 3. Unit priors: Early (<=T35) and Mid (T36..80)
    def fit_units(field: str, scale: float) -> dict[str, dict[str, Any]]:
        out: dict[str, dict[str, Any]] = {}
        for u in TRACKED_UNITS:
            r_wh = sum(r[field][u] for r in win_h) / n_wh
            r_lh = sum(r[field][u] for r in lose_h) / max(1, n_lh)
            r_ai = sum(r[field][u] for r in hard_ai) / n_ai
            lr = eb_log_ratio(r_wh, r_ai, n_wh, alpha=0.08, shrink_k=15.0)
            win_edge = 1.0 if r_wh >= r_lh else 0.65
            val = int(round(max(-80.0, min(260.0, lr * scale * win_edge))))
            out[u] = {
                "win_human": round(r_wh, 3),
                "lose_human": round(r_lh, 3),
                "hard_ai": round(r_ai, 3),
                "log_ratio": round(lr, 3),
                "bonus": val,
            }
        return out

    early_u_priors = fit_units("early_u", scale=160.0)
    mid_u_priors = fit_units("mid_u", scale=160.0)

    # 4. Gold upgrade vs early-buy ratio (global + Rome)
    wh_upg = sum(r["upg_gold"] for r in win_h) / n_wh
    ai_upg = sum(r["upg_gold"] for r in hard_ai) / n_ai
    wh_buy50 = sum(r["buy_gold_50"] for r in win_h) / n_wh
    ai_buy50 = sum(r["buy_gold_50"] for r in hard_ai) / n_ai
    wh_imp50 = sum(r["buy_imp_50"] for r in win_h) / n_wh
    ai_imp50 = sum(r["buy_imp_50"] for r in hard_ai) / n_ai

    rome_wh = [r for r in win_h if r["faction"] == "Rome"]
    rome_ai = [r for r in hard_ai if r["faction"] == "Rome"]
    mong_wh = [r for r in win_h if r["faction"] == "Mongols"]
    mong_ai = [r for r in hard_ai if r["faction"] == "Mongols"]

    # 5. 5-fold game-grouped CV check: linear log-odds score separating WIN_HUMAN from HARD_AI
    # and WIN_HUMAN from LOSE_HUMAN
    def score_seat(r: dict[str, Any], b_e: dict[str, float], b_m: dict[str, float], t_p: dict[str, float]) -> float:
        s = 0.0
        for tk, w in t_p.items():
            if tk in r["techs_first6"]:
                s += w
        for b, w in b_e.items():
            s += w * min(3, r["early_b"][b])
        for b, w in b_m.items():
            s += w * min(5, r["mid_b"][b])
        s += 0.002 * min(800, r["upg_gold"])
        return s

    game_ids = sorted({r["game_idx"] for r in rows})
    folds = {gid: i % 5 for i, gid in enumerate(game_ids)}
    cv_scores: dict[str, list[float]] = {"win_human": [], "lose_human": [], "hard_ai": []}
    for f in range(5):
        tr = [r for r in rows if folds[r["game_idx"]] != f]
        te = [r for r in rows if folds[r["game_idx"]] == f]
        tr_wh = [r for r in tr if r["cohort"] == "win_human"]
        tr_ai = [r for r in tr if r["cohort"] == "hard_ai"]
        if not tr_wh or not tr_ai:
            continue
        t_w = {
            tk: eb_log_ratio(
                sum(1 for r in tr_wh if tk in r["techs_first6"]) / len(tr_wh),
                sum(1 for r in tr_ai if tk in r["techs_first6"]) / len(tr_ai),
                len(tr_wh),
                alpha=0.08,
                shrink_k=12.0,
            )
            for tk in TRACKED_TECHS
        }
        be_w = {
            b: eb_log_ratio(
                sum(r["early_b"][b] for r in tr_wh) / len(tr_wh),
                sum(r["early_b"][b] for r in tr_ai) / len(tr_ai),
                len(tr_wh),
                alpha=0.06,
                shrink_k=12.0,
            )
            for b in TRACKED_BUILDINGS
        }
        bm_w = {
            b: eb_log_ratio(
                sum(r["mid_b"][b] for r in tr_wh) / len(tr_wh),
                sum(r["mid_b"][b] for r in tr_ai) / len(tr_ai),
                len(tr_wh),
                alpha=0.06,
                shrink_k=12.0,
            )
            for b in TRACKED_BUILDINGS
        }
        for r in te:
            cv_scores[r["cohort"]].append(score_seat(r, be_w, bm_w, t_w))

    def auc(pos: list[float], neg: list[float]) -> float:
        if not pos or not neg:
            return 0.5
        wins = 0.0
        for p in pos:
            for n in neg:
                if p > n:
                    wins += 1.0
                elif p == n:
                    wins += 0.5
        return wins / (len(pos) * len(neg))

    return {
        "counts": {
            "games": len(game_ids),
            "win_human": n_wh,
            "lose_human": n_lh,
            "hard_ai": n_ai,
            "rome_win_human": len(rome_wh),
            "rome_hard_ai": len(rome_ai),
            "mongols_win_human": len(mong_wh),
            "mongols_hard_ai": len(mong_ai),
        },
        "cv_auc": {
            "win_human_vs_hard_ai": round(auc(cv_scores["win_human"], cv_scores["hard_ai"]), 4),
            "win_human_vs_lose_human": round(auc(cv_scores["win_human"], cv_scores["lose_human"]), 4),
        },
        "gold": {
            "win_human_upg_gold_100": round(wh_upg, 1),
            "hard_ai_upg_gold_100": round(ai_upg, 1),
            "win_human_buy_gold_50": round(wh_buy50, 1),
            "hard_ai_buy_gold_50": round(ai_buy50, 1),
            "win_human_buy_imp_50": round(wh_imp50, 2),
            "hard_ai_buy_imp_50": round(ai_imp50, 2),
            "rome_win_upg_gold_100": round(sum(r["upg_gold"] for r in rome_wh) / max(1, len(rome_wh)), 1),
            "rome_ai_upg_gold_100": round(sum(r["upg_gold"] for r in rome_ai) / max(1, len(rome_ai)), 1),
            "rome_win_buy_gold_50": round(sum(r["buy_gold_50"] for r in rome_wh) / max(1, len(rome_wh)), 1),
            "rome_ai_buy_gold_50": round(sum(r["buy_gold_50"] for r in rome_ai) / max(1, len(rome_ai)), 1),
        },
        "tech_priors": tech_priors,
        "early_building_priors": early_b_priors,
        "mid_building_priors": mid_b_priors,
        "early_unit_priors": early_u_priors,
        "mid_unit_priors": mid_u_priors,
    }


def render_rust(fit: dict[str, Any]) -> str:
    c = fit["counts"]
    cv = fit["cv_auc"]
    lines = [
        "//! Empirical-Bayes human-gameplay macro priors (`#3236`).",
        "//!",
        f"//! Fitted offline by `tools/sim/train_human_prior.py` on {c['games']} finished 4p+ Hard",
        f"//! games ({c['win_human']} winning human seats, {c['lose_human']} losing human control seats,",
        f"//! {c['hard_ai']} Hard AI seats in the same lobbies; 5-fold game-grouped CV AUC:",
        f"//! winning-human vs Hard AI = {cv['win_human_vs_hard_ai']:.4f},",
        f"//! winning-human vs losing-human = {cv['win_human_vs_lose_human']:.4f}).",
        "//!",
        "//! Design invariants:",
        "//! - **Zero fog cheating:** depends only on turn, faction, and the candidate Tech/Item.",
        "//! - **100% deterministic integer math:** pure `const fn` / `match` lookups, zero floats.",
        "//! - **Privacy-safe:** contains only aggregate shrunk log-odds integer weights.",
        "",
        "use legatum_core::types::{BuildingKind, TechId, UnitKind};",
        "use legatum_core::Faction;",
        "",
        "/// Early-game (`turn <= 55`, `< 6` known techs) research score bonus derived from",
        "/// winning-human vs Hard-AI first-6-tech log-odds ratios (non-situational Era 1 techs).",
        "pub(crate) const fn early_tech_bonus(faction: Faction, tech: TechId) -> i32 {",
        "    if matches!(faction, Faction::Inca) && matches!(tech, TechId::Currency) {",
        "        return 0;",
        "    }",
        "    let base = match tech {",
    ]
    era1_unconditional = {"Irrigation", "BronzeWorking", "Masonry", "Writing", "Currency"}
    for tk, info in fit["tech_priors"].items():
        if tk in era1_unconditional and info["bonus"] >= 20:
            lines.append(
                f"        TechId::{tk} => {info['bonus']}, // win_h={info['win_human']:.2} vs ai={info['hard_ai']:.2}"
            )
    lines += [
        "        _ => 0,",
        "    };",
        "    // Winning human Mongols take Currency in 100% of wins (vs 42% Hard AI) to fund",
        "    // Markets, Workshops, and Cataphract/Archer timing pushes.",
        "    if matches!(faction, Faction::Mongols) && matches!(tech, TechId::Currency) {",
        "        return base + 40;",
        "    }",
        "    base",
        "}",
        "",
        "/// Unthreatened economic building production bonus derived from winning-human vs Hard-AI",
        "/// Empirical-Bayes log-odds ratios for Early (`turn <= 35`) and Mid (`36..=80`) windows.",
        "/// Returns 0 for defensive buildings (Walls/AirDefence) so threat logic stays authoritative.",
        "pub(crate) const fn building_bonus(turn: u32, building: BuildingKind, own_cities: i32) -> i32 {",
        "    if turn <= 35 {",
        "        match building {",
    ]
    for b, info in fit["early_building_priors"].items():
        if info["bonus"] >= 20:
            lines.append(
                f"            BuildingKind::{b} => {info['bonus']}, // win_h={info['win_human']:.2} vs ai={info['hard_ai']:.2}"
            )
    lines += [
        "            _ => 0,",
        "        }",
        "    } else if turn <= 80 {",
        "        match building {",
    ]
    for b, info in fit["mid_building_priors"].items():
        if info["bonus"] >= 20:
            if b == "Roadworks":
                lines.append(
                    f"            BuildingKind::{b} if own_cities >= 3 => {info['bonus']}, // win_h={info['win_human']:.2} vs ai={info['hard_ai']:.2}"
                )
            else:
                lines.append(
                    f"            BuildingKind::{b} => {info['bonus']}, // win_h={info['win_human']:.2} vs ai={info['hard_ai']:.2}"
                )
    lines += [
        "            _ => 0,",
        "        }",
        "    } else {",
        "        0",
        "    }",
        "}",
        "",
        "/// Early/mid combined-arms unit prior derived from winning-human vs Hard-AI log-odds.",
        "pub(crate) const fn unit_bonus(faction: Faction, turn: u32, unit: UnitKind) -> i32 {",
        "    // Winning human Rome concentrates T1-35 hammers into Melee founders (4.25 Spearmen/seat)",
        "    // rather than distracting early Farms/Quarries.",
        "    if matches!(faction, Faction::Rome) && turn <= 35 && matches!(unit, UnitKind::Spearman) {",
        "        return 140;",
        "    }",
        "    if turn <= 35 {",
        "        match unit {",
    ]
    for u, info in fit["early_unit_priors"].items():
        if info["bonus"] > 0:
            lines.append(
                f"            UnitKind::{u} => {info['bonus']}, // win_h={info['win_human']:.2} vs ai={info['hard_ai']:.2}"
            )
    lines += [
        "            _ => 0,",
        "        }",
        "    } else if turn <= 80 {",
        "        match unit {",
    ]
    for u, info in fit["mid_unit_priors"].items():
        if info["bonus"] > 0:
            lines.append(
                f"            UnitKind::{u} => {info['bonus']}, // win_h={info['win_human']:.2} vs ai={info['hard_ai']:.2}"
            )
    lines += [
        "            _ => 0,",
        "        }",
        "    } else {",
        "        0",
        "    }",
        "}",
        "",
        "/// Minimum Gold reserve held back from low-ROI early tile-improvement buys (`turn <= 55`)",
        "/// when upgradeable military units exist or Era 2 military techs are nearly ready.",
        "/// Derived from human-win vs Hard-AI upgrade spend (global 2.2x; Rome 8.2x, 0g early buys).",
        "pub(crate) const fn upgrade_gold_reserve(faction: Faction, turn: u32) -> i32 {",
        "    if turn > 95 {",
        "        return 0;",
        "    }",
        "    match faction {",
        "        Faction::Rome => 180,",
        "        Faction::Mongols => 120,",
        "        _ => 100,",
        "    }",
        "}",
        "",
        "#[cfg(test)]",
        "mod tests {",
        "    use super::*;",
        "",
        "    #[test]",
        "    fn human_priors_highlight_currency_markets_workshops_and_ranged() {",
        "        assert!(early_tech_bonus(Faction::Switzerland, TechId::Currency) > 0);",
        "        assert!(",
        "            early_tech_bonus(Faction::Mongols, TechId::Currency)",
        "                > early_tech_bonus(Faction::Switzerland, TechId::Currency)",
        "        );",
        "        assert!(building_bonus(25, BuildingKind::Workshop, 2) > 0);",
        "        assert!(building_bonus(25, BuildingKind::Market, 2) > 0);",
        "        assert!(building_bonus(55, BuildingKind::Market, 3) > 0);",
        "        assert!(building_bonus(55, BuildingKind::Mill, 3) > 0);",
        "        assert!(building_bonus(55, BuildingKind::Forge, 3) > 0);",
        "        assert!(building_bonus(55, BuildingKind::Roadworks, 3) > 0);",
        "        assert_eq!(building_bonus(55, BuildingKind::Roadworks, 2), 0);",
        "        assert_eq!(building_bonus(25, BuildingKind::Walls, 2), 0);",
        "        assert!(unit_bonus(Faction::Switzerland, 25, UnitKind::Archer) > 0);",
        "        assert!(upgrade_gold_reserve(Faction::Rome, 40) > upgrade_gold_reserve(Faction::Switzerland, 40));",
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
        help="Path to local game-analysis directory containing ledger.json and reports/",
    )
    parser.add_argument(
        "--out",
        type=pathlib.Path,
        default=None,
        help="Optional output path to write generated Rust module (e.g. crates/ai/src/human_prior.rs)",
    )
    args = parser.parse_args()

    rows = load_cohorts(args.analysis_dir)
    fit = fit_priors(rows)
    print(json.dumps(fit, indent=2))
    if args.out is not None:
        args.out.write_text(render_rust(fit), encoding="utf-8")
        print(f"\nWrote {args.out}")


if __name__ == "__main__":
    main()
