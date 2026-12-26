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
    mid_city_turns: int = 200,
    tech_seq: list[str] | None = None,
    mid_b: dict[str, int] | None = None,
    upg_gold: int = 100,
    buy_gold_50: int = 50,
) -> dict:
    return {
        "game_idx": game_idx,
        "cohort": cohort,
        "faction": faction,
        "mid_city_turns": mid_city_turns,
        "mid_b": collections.Counter(mid_b or {}),
        "tech_seq": list(tech_seq or []),
        "upg_gold": upg_gold,
        "buy_gold_50": buy_gold_50,
    }


class TrainHumanPriorTests(unittest.TestCase):
    def test_city_turn_normalization_removes_survivorship_bias(self) -> None:
        rows = []
        for g in range(1, 21):
            # Winning humans have 2x as many city-turns (300 vs 150):
            # - Workshop is 3 vs 1.5 -> identical rate per city-turn (1.0 vs 1.0) -> bonus MUST be 0!
            # - Market is 6 vs 1 -> 3x rate per city-turn -> bonus MUST be > 0!
            # - Mill & Roadworks also genuinely higher per city-turn -> bonus MUST be > 0!
            rows.append(
                _make_row(
                    g,
                    "win_human",
                    mid_city_turns=300,
                    tech_seq=["Irrigation", "BronzeWorking", "Masonry", "Currency", "Writing"],
                    mid_b={"Workshop": 3, "Market": 6, "Mill": 1, "University": 1, "Roadworks": 2},
                    upg_gold=400,
                    buy_gold_50=0,
                )
            )
            rows.append(
                _make_row(
                    g,
                    "lose_human",
                    mid_city_turns=150,
                    tech_seq=["Irrigation", "BronzeWorking", "Currency"],
                    mid_b={"Workshop": 2, "Market": 1, "Mill": 0, "University": 0, "Roadworks": 0},
                    upg_gold=150,
                    buy_gold_50=40,
                )
            )
            for _ in range(4):
                rows.append(
                    _make_row(
                        g,
                        "hard_ai",
                        mid_city_turns=150,
                        tech_seq=["Masonry", "Irrigation", "BronzeWorking", "Writing", "IronWorking"],
                        mid_b={"Workshop": 1, "Market": 1, "Mill": 0, "University": 0, "Roadworks": 0},
                        upg_gold=120,
                        buy_gold_50=100,
                    )
                )

        fit = thp.fit_priors(rows)
        self.assertGreater(fit["currency_first5"]["bonus"], 0)
        self.assertEqual(fit["mid_building_priors"]["Workshop"]["bonus"], 0)
        self.assertGreater(fit["mid_building_priors"]["Market"]["bonus"], 0)
        self.assertGreater(fit["mid_building_priors"]["Mill"]["bonus"], 0)
        self.assertGreater(fit["mid_building_priors"]["Roadworks"]["bonus"], 0)

        rust = thp.render_rust(fit)
        self.assertIn("established_building_bonus", rust)
        self.assertIn("BuildingKind::Market", rust)
        self.assertIn("BuildingKind::Roadworks", rust)
        self.assertNotIn("BuildingKind::Workshop =>", rust)


if __name__ == "__main__":
    unittest.main()
