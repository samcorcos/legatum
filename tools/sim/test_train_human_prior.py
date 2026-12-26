#!/usr/bin/env python3
"""Unit tests for tools/sim/train_human_prior.py (#3236)."""

from __future__ import annotations

import collections
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import train_human_prior as thp  # noqa: E402


def _make_row(
    game_idx: int,
    cohort: str,
    faction: str = "Switzerland",
    *,
    techs: list[str] | None = None,
    early_b: dict[str, int] | None = None,
    mid_b: dict[str, int] | None = None,
    early_u: dict[str, int] | None = None,
    mid_u: dict[str, int] | None = None,
    upg_gold: int = 100,
    buy_gold_50: int = 50,
) -> dict:
    return {
        "game_idx": game_idx,
        "cohort": cohort,
        "faction": faction,
        "early_b": collections.Counter(early_b or {}),
        "mid_b": collections.Counter(mid_b or {}),
        "early_u": collections.Counter(early_u or {}),
        "mid_u": collections.Counter(mid_u or {}),
        "early_imp": 0,
        "techs_first6": list(techs or []),
        "upg_cnt": 1,
        "upg_gold": upg_gold,
        "buy_gold_50": buy_gold_50,
        "buy_imp_50": 0,
        "buy_gold_100": buy_gold_50,
        "founded_50": 2,
        "captured_100": 1,
    }


class TrainHumanPriorTests(unittest.TestCase):
    def test_fit_priors_and_render_rust_contains_expected_signals(self) -> None:
        rows = []
        for g in range(1, 21):
            rows.append(
                _make_row(
                    g,
                    "win_human",
                    techs=["Irrigation", "BronzeWorking", "Currency", "Writing"],
                    early_b={"Workshop": 1, "Market": 1, "Library": 1},
                    mid_b={"Market": 3, "Mill": 1, "Roadworks": 1},
                    early_u={"Archer": 1},
                    mid_u={"Phalangite": 1, "Cataphract": 1},
                    upg_gold=400,
                    buy_gold_50=20,
                )
            )
            rows.append(
                _make_row(
                    g,
                    "lose_human",
                    techs=["Irrigation", "BronzeWorking", "Currency"],
                    early_b={"Workshop": 0, "Market": 0},
                    mid_b={"Market": 1, "Mill": 0, "Roadworks": 0},
                    upg_gold=150,
                    buy_gold_50=40,
                )
            )
            for _ in range(4):
                rows.append(
                    _make_row(
                        g,
                        "hard_ai",
                        techs=["Irrigation", "BronzeWorking", "Masonry", "IronWorking"],
                        early_b={"Granary": 1},
                        mid_b={"Market": 1},
                        early_u={"Spearman": 1},
                        upg_gold=120,
                        buy_gold_50=100,
                    )
                )

        fit = thp.fit_priors(rows)
        self.assertGreater(fit["cv_auc"]["win_human_vs_hard_ai"], 0.9)
        self.assertGreater(fit["cv_auc"]["win_human_vs_lose_human"], 0.7)
        self.assertGreater(fit["tech_priors"]["Currency"]["bonus"], 0)
        self.assertGreater(fit["early_building_priors"]["Market"]["bonus"], 0)
        self.assertGreater(fit["early_building_priors"]["Workshop"]["bonus"], 0)
        self.assertGreater(fit["mid_building_priors"]["Roadworks"]["bonus"], 0)
        self.assertGreater(fit["early_unit_priors"]["Archer"]["bonus"], 0)

        rust = thp.render_rust(fit)
        self.assertIn("TechId::Currency", rust)
        self.assertIn("BuildingKind::Market", rust)
        self.assertIn("BuildingKind::Roadworks if own_cities >= 3", rust)
        self.assertNotIn("Sailing", rust)  # situational coastal tech excluded from Era 1 prior


if __name__ == "__main__":
    unittest.main()
