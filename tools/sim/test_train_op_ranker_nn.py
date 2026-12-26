"""Unit tests for tools/sim/train_op_ranker_nn.py.

  python3 -m unittest tools/sim/test_train_op_ranker_nn.py -v
"""

from __future__ import annotations

import csv
import importlib.util
import os
import random
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location("train_op_ranker_nn", os.path.join(HERE, "train_op_ranker_nn.py"))
assert SPEC is not None and SPEC.loader is not None
mod = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = mod
SPEC.loader.exec_module(mod)

# Exact hard-coded producer header from crates/sim/examples/op_opportunity_bench.rs.
LANE6_HEADER = [
    "game_id", "map_seed", "source_kind", "turn", "seat", "faction", "op_kind", "target_id", "op_buy", "salts",
    "f_op_is_strike", "f_op_is_defend", "f_op_is_expand", "f_op_buy",
    "f_strike_force_ratio", "f_strike_dist", "f_strike_walls", "f_strike_era_gap",
    "f_strike_treasury_ratio", "f_strike_active_wars", "f_strike_target_vp",
    "f_strike_home_threat", "f_strike_at_war", "f_strike_target_hp_pct",
    "f_strike_mil_ready", "f_strike_target_visible", "f_strike_turn_phase",
    "f_defend_home_threat", "f_defend_force_ratio", "f_defend_city_vp",
    "f_expand_cities_gap", "f_expand_home_threat", "f_expand_turn_phase",
    "incumbent_won", "cand_won", "delta_win", "disc_delta_win", "conf_delta_win",
    "finished_rate", "t20_captured", "t20_retained", "incumbent_end_turn", "cand_end_turn", "op_took", "op_outcome",
]


def _lane6_row(
    gid: str, mseed: int, turn: int, seat: int, op: str, feats: dict[str, int],
    dw: float, disc: float | None, conf: float | None, *, tid: int = -1, buy: int = 0, src: str = "selfplay",
    finished_rate: object = 1.0, op_took: object = 1.0, extra: list[object] | None = None,
) -> list[object]:
    row: list[object] = [
        gid, mseed, src, turn, seat, "Rome", op, tid, buy, 4,
        *(feats.get(c, 0) for c in mod.ALLOWED_FEATURES),
        0.5, round(0.5 + dw, 6), round(dw, 6), "" if disc is None else round(disc, 6), "" if conf is None else round(conf, 6),
        finished_rate, 0.2, 0.1, 120.0, 118.0, 0.0 if (op == "continue" and op_took == 1.0) else op_took, "captured",
    ]
    return row + (extra or [])


def _write_csv(path: str, header: list[str], rows: list[list[object]]) -> None:
    with open(path, "w", newline="", encoding="utf-8") as fh:
        w = csv.writer(fh)
        w.writerow(header)
        w.writerows(rows)


def _make_interaction_dataset(n_games: int = 36, seed: int = 7) -> mod.Dataset:
    rng = random.Random(seed)
    rows: list[mod.CandidateRow] = []
    i_st, i_fr, i_wa = (mod.ALLOWED_FEATURES.index(k) for k in ("f_op_is_strike", "f_strike_force_ratio", "f_strike_walls"))
    n_f = len(mod.ALLOWED_FEATURES)
    for g in range(n_games):
        for turn in (20, 40, 60):
            rows.append(mod.CandidateRow(f"g{g}", 9000 + g, "selfplay", turn, 0, "", "continue", -1, (0,) * n_f, 0.0, 0.0, 0.0))
            for tid, (fr, wa) in enumerate([(1000, 1000), (0, 0), (1000, 0), (0, 1000)]):
                fv = [0] * n_f
                fv[i_st], fv[i_fr], fv[i_wa] = 1000, fr, wa
                true_dw = 0.16 if ((fr == 1000) != (wa == 1000)) else -0.16
                d1, d2 = max(-1.0, min(1.0, true_dw + rng.gauss(0, 0.02))), max(-1.0, min(1.0, true_dw + rng.gauss(0, 0.02)))
                rows.append(mod.CandidateRow(f"g{g}", 9000 + g, "selfplay", turn, 0, "", "strike", tid, tuple(fv), 0.5 * (d1 + d2), d1, d2))
    return mod.build_dataset(rows, mod.ALLOWED_FEATURES)


class TrainOpRankerTests(unittest.TestCase):
    def test_exact_lane6_schema_and_input_integrity(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = os.path.join(tmp, "lane6.csv")
            _write_csv(p, LANE6_HEADER, [
                _lane6_row("g0", 9001, 20, 0, "continue", {}, 0.0, 0.0, 0.0, src="tape"),
                _lane6_row("g0", 9001, 20, 0, "strike", {"f_op_is_strike": 1000, "f_strike_force_ratio": 1200}, 0.12, 0.10, 0.14, tid=3, src="tape"),
                _lane6_row("g0", 9001, 20, 0, "strike", {"f_op_is_strike": 1000, "f_strike_force_ratio": 800}, -0.05, -0.04, -0.06, tid=7, src="tape"),
                _lane6_row("g0", 9001, 20, 0, "strike", {"f_op_is_strike": 1000, "f_strike_force_ratio": 900}, 0.25, 0.25, 0.25, tid=9, src="tape", op_took=0.5),
            ])
            ds = mod.load_counterfactual_csv([p])
            self.assertEqual(ds.feature_names, mod.ALLOWED_FEATURES)
            self.assertEqual(len(ds.rows), 3)  # refused op (op_took=0.5) dropped
            self.assertEqual(list(ds.positions.keys()), [("g0", 9001, 20, 0)])
            self.assertEqual(ds.rows[0].source_kind, "tape")
            self.assertIn(p, ds.input_hashes or {})

            # Missing continue row -> rejected.
            p_nocont = os.path.join(tmp, "nocont.csv")
            _write_csv(p_nocont, LANE6_HEADER, [_lane6_row("g0", 9001, 20, 0, "strike", {"f_op_is_strike": 1000}, 0.1, 0.1, 0.1, tid=1)])
            with self.assertRaises(ValueError):
                mod.load_counterfactual_csv([p_nocont])

            # Incomplete header missing a canonical feature -> rejected.
            drop_idx = LANE6_HEADER.index("f_op_buy")
            bad_hdr = LANE6_HEADER[:drop_idx] + LANE6_HEADER[drop_idx + 1 :]
            bad_row = _lane6_row("g0", 9001, 20, 0, "continue", {}, 0.0, 0.0, 0.0)
            p_hdr = os.path.join(tmp, "badhdr.csv")
            _write_csv(p_hdr, bad_hdr, [bad_row[:drop_idx] + bad_row[drop_idx + 1 :]])
            with self.assertRaises(ValueError):
                mod.load_counterfactual_csv([p_hdr])

            for bad in ("incumbent_won", "cand_won", "disc_delta_win", "conf_delta_win", "t20_captured", "finished_rate", "op_took", "enemy_gold_hidden"):
                with self.assertRaises(ValueError):
                    mod.load_counterfactual_csv([p], feature_cols=[bad])
            with self.assertRaises(ValueError):
                mod.load_counterfactual_csv([p, p])  # duplicate rows

            p_inc = os.path.join(tmp, "incomplete.csv")
            _write_csv(p_inc, LANE6_HEADER, [_lane6_row("g0", 9001, 20, 0, "continue", {}, 0.0, 0.0, 0.0, finished_rate=0.75)])
            with self.assertRaises(ValueError):
                mod.load_counterfactual_csv([p_inc])

            p_bps = os.path.join(tmp, "bps.csv")
            _write_csv(p_bps, LANE6_HEADER, [_lane6_row("g0", 9001, 20, 0, "strike", {"f_op_is_strike": 1000}, 800.0, 800.0, 800.0, tid=1)])
            with self.assertRaises(ValueError):
                mod.load_counterfactual_csv([p_bps])

            p_rv = os.path.join(tmp, "rv.csv")
            _write_csv(p_rv, LANE6_HEADER + ["rules_version"], [
                _lane6_row("g0", 9001, 20, 0, "continue", {}, 0.0, 0.0, 0.0, extra=[150]),
                _lane6_row("g1", 9002, 20, 0, "continue", {}, 0.0, 0.0, 0.0, extra=[151]),
            ])
            with self.assertRaises(ValueError):
                mod.load_counterfactual_csv([p_rv])

            # Blank, >1, or NaN finished_rate / op_took must be rejected.
            for idx, (fr, ot) in enumerate([("", 1.0), (1.2, 1.0), ("nan", 1.0), (1.0, ""), (1.0, 1.2), (1.0, "nan")]):
                p_bad = os.path.join(tmp, f"badrate_{idx}.csv")
                _write_csv(p_bad, LANE6_HEADER, [
                    _lane6_row("g0", 9001, 20, 0, "continue", {}, 0.0, 0.0, 0.0),
                    _lane6_row("g0", 9001, 20, 0, "strike", {"f_op_is_strike": 1000}, 0.1, 0.1, 0.1, tid=1, finished_rate=fr, op_took=ot),
                ])
                with self.assertRaises(ValueError):
                    mod.load_counterfactual_csv([p_bad])

            # Blank disc_delta_win with valid conf_delta_win must NOT claim split_salt_confirmed.
            p_nodisc = os.path.join(tmp, "nodisc.csv")
            _write_csv(p_nodisc, LANE6_HEADER, [
                _lane6_row("g0", 9001, 20, 0, "continue", {}, 0.0, None, 0.0),
                _lane6_row("g0", 9001, 20, 0, "strike", {"f_op_is_strike": 1000}, 0.2, None, 0.2, tid=1),
            ])
            ds_nd = mod.load_counterfactual_csv([p_nodisc])
            m_nd = mod.evaluate_ranker_scores(ds_nd, [0, 100])
            self.assertFalse(m_nd["split_salt_confirmed"])
            self.assertIsNone(m_nd["oracle_lift_pp"])

            # Observed vs expected rules_version: versioned train paired with unversioned test must fail.
            p_vtr = os.path.join(tmp, "vtr.csv")
            _write_csv(p_vtr, LANE6_HEADER + ["rules_version"], [
                _lane6_row("g0", 9001, 20, 0, "continue", {}, 0.0, 0.0, 0.0, extra=[167]),
                _lane6_row("g0", 9001, 20, 0, "strike", {"f_op_is_strike": 1000}, 0.1, 0.1, 0.1, tid=1, extra=[167]),
            ])
            tr_v = mod.load_counterfactual_csv([p_vtr])
            self.assertEqual(tr_v.rules_version, 167)
            with self.assertRaises(ValueError):
                mod.load_counterfactual_csv([p], expected_rules_version=tr_v.rules_version)
            # Unversioned CSV has observed rules_version=None (never stamped with assumed version).
            self.assertIsNone(ds.rules_version)

    def test_connected_components_split_seed_and_dynamic_leak_check(self):
        specs = [("g0", 9001, ""), ("g1", 9001, ""), ("g2", 9002, "alice"), ("g3", 9003, "alice")] + [(f"g{i}", 9000 + i, "") for i in range(4, 14)]
        rows = [
            r for gid, ms, pid in specs for r in (
                mod.CandidateRow(gid, ms, "selfplay", 20, 0, pid, "continue", -1, (0,), 0.0, 0.0, 0.0),
                mod.CandidateRow(gid, ms, "selfplay", 20, 0, pid, "strike", 1, (1000,), 0.05, 0.05, 0.05),
            )
        ]
        ds = mod.build_dataset(rows, ("f_op_is_strike",))
        tr, va, te = mod.split_train_val_test(ds, val_frac=0.2, test_frac=0.2, split_seed=1337)
        self.assertTrue(mod.verify_leak_free(tr, va, te)["verified"])
        self.assertEqual((tr.groups, va.groups, te.groups), tuple(x.groups for x in mod.split_train_val_test(ds, val_frac=0.2, test_frac=0.2, split_seed=1337)))
        self.assertFalse(mod.verify_leak_free(tr, tr)["verified"])
        with self.assertRaises(ValueError):
            mod.split_train_val_test(tr, val_frac=0.2, split_seed=1337, pre_test_ds=tr)

    def test_null_signal_never_reopens_and_unbiased_split_salt_oracle(self):
        reopens, keep_readables, conf_or, naive_or = 0, 0, [], []
        for s in range(40):
            rng = random.Random(1000 + s)
            rows = []
            for g in range(60):
                for turn in (20, 40, 60):
                    rows.append(mod.CandidateRow(f"g{g}", 5000 + g, "selfplay", turn, 0, "", "continue", -1, (0,), 0.0, 0.0, 0.0))
                    for tid in range(4):
                        d1 = sum(rng.choice((-0.5, 0.5)) for _ in range(4)) / 4.0
                        d2 = sum(rng.choice((-0.5, 0.5)) for _ in range(4)) / 4.0
                        rows.append(mod.CandidateRow(f"g{g}", 5000 + g, "selfplay", turn, 0, "", "strike", tid, (1000,), 0.5 * (d1 + d2), d1, d2))
            ds = mod.build_dataset(rows, ("f_op_is_strike",))
            nn_s, dir_s, dis_s = ([rng.randint(-500, 500) for _ in ds.rows] for _ in range(3))
            m_nn, m_dir, m_dis = (mod.evaluate_ranker_scores(ds, sc) for sc in (nn_s, dir_s, dis_s))
            conf_or.append(m_nn["oracle_lift_pp"])
            naive_or.append(m_nn["naive_oracle_lift_pp"])
            comp = "distilled_readable_i32" if (s % 2 == 0) else "direct_readable_i32"
            sel_s = dis_s if comp == "distilled_readable_i32" else dir_s
            v = mod.compute_distillation_verdict(
                m_dir, m_nn, m_dis, mod.teacher_student_agreement(ds, nn_s, dis_s),
                mod.cluster_bootstrap_diff_ci(ds, nn_s, dis_s, n_boot=100, seed=s),
                mod.cluster_bootstrap_diff_ci(ds, nn_s, dir_s, n_boot=100, seed=s + 1),
                mod.cluster_bootstrap_diff_ci(ds, nn_s, None, n_boot=100, seed=s + 2),
                selected_comparator=comp,
                selected_inc_ci=mod.cluster_bootstrap_diff_ci(ds, sel_s, None, n_boot=100, seed=s + 3),
            )
            self.assertNotIn("ship", v["recommendation"].lower())
            reopens += int(v["reopen_2026_12_08_prescreen"])
            keep_readables += int(v["verdict"] == "KEEP_READABLE")
        self.assertEqual(reopens, 0)
        self.assertLessEqual(keep_readables, 4)
        self.assertGreater(sum(naive_or) / len(naive_or), 10.0)
        self.assertLess(abs(sum(conf_or) / len(conf_or)), 2.0)

        # Small test splits (1, 2, 5, 9 components) must ALWAYS return INCONCLUSIVE and never reopen.
        for n_comp in (1, 2, 5, 9):
            for s in range(25):
                rng = random.Random(7000 + n_comp * 100 + s)
                rows = []
                for g in range(n_comp):
                    rows.append(mod.CandidateRow(f"sm{g}", 6000 + g, "selfplay", 40, 0, "", "continue", -1, (0,), 0.0, 0.0, 0.0))
                    for tid in range(3):
                        dw = rng.choice((-0.5, 0.5))
                        rows.append(mod.CandidateRow(f"sm{g}", 6000 + g, "selfplay", 40, 0, "", "strike", tid, (1000,), dw, dw, dw))
                ds_sm = mod.build_dataset(rows, ("f_op_is_strike",))
                nn_s, dir_s, dis_s = ([rng.randint(-500, 500) for _ in ds_sm.rows] for _ in range(3))
                m_nn, m_dir, m_dis = (mod.evaluate_ranker_scores(ds_sm, sc) for sc in (nn_s, dir_s, dis_s))
                comp = "distilled_readable_i32" if (s % 2 == 0) else "direct_readable_i32"
                sel_s = dis_s if comp == "distilled_readable_i32" else dir_s
                ci_dist = mod.cluster_bootstrap_diff_ci(ds_sm, nn_s, dis_s, n_boot=80, seed=s)
                ci_dir = mod.cluster_bootstrap_diff_ci(ds_sm, nn_s, dir_s, n_boot=80, seed=s + 1)
                if n_comp < 2:
                    self.assertIsNone(ci_dist[1])
                    self.assertIsNone(ci_dist[2])
                    self.assertIsNone(ci_dir[1])
                    self.assertIsNone(ci_dir[2])
                v_sm = mod.compute_distillation_verdict(
                    m_dir, m_nn, m_dis, mod.teacher_student_agreement(ds_sm, nn_s, dis_s),
                    ci_dist, ci_dir,
                    mod.cluster_bootstrap_diff_ci(ds_sm, nn_s, None, n_boot=80, seed=s + 2),
                    selected_comparator=comp,
                    selected_inc_ci=mod.cluster_bootstrap_diff_ci(ds_sm, sel_s, None, n_boot=80, seed=s + 3),
                )
                self.assertEqual(v_sm["verdict"], "INCONCLUSIVE")
                self.assertFalse(v_sm["reopen_2026_12_08_prescreen"])

        v_undef = mod.compute_distillation_verdict(
            {"policy_lift_pp": 5.0}, {"policy_lift_pp": 5.0}, {"policy_lift_pp": 1.0},
            {"top1_agreement_pct": 80.0, "pairwise_agreement_pct": 80.0, "pairwise_diff_r2": 0.5},
            (4.0, 2.0, 6.0), (0.0, -1.0, 1.0), (5.0, 3.0, 7.0),
            selected_comparator="direct_readable_i32",
        )
        self.assertIsNone(v_undef["distillation_loss_fraction"])
        self.assertIsNone(v_undef["distillation_retained_fraction"])
        v_neg = mod.compute_distillation_verdict(
            {"policy_lift_pp": -3.0}, {"policy_lift_pp": -2.0}, {"policy_lift_pp": -3.0},
            {"top1_agreement_pct": 90.0, "pairwise_agreement_pct": 90.0, "pairwise_diff_r2": 0.9},
            (1.0, -0.5, 2.5), (1.0, -0.5, 2.5), (-2.0, -4.0, 0.0),
            selected_comparator="distilled_readable_i32",
        )
        self.assertEqual(v_neg["verdict"], "INCONCLUSIVE")
        self.assertNotIn("ship", v_neg["recommendation"].lower())

        # Wide direct CI [-2, +12] must keep verdict INCONCLUSIVE even when distilled CI [3, 5] clears 0.
        v_wide_dir = mod.compute_distillation_verdict(
            {"policy_lift_pp": 3.0, "components": 24},
            {"policy_lift_pp": 8.0, "components": 24},
            {"policy_lift_pp": 4.0, "components": 24},
            {"top1_agreement_pct": 60.0, "pairwise_agreement_pct": 60.0, "pairwise_diff_r2": 0.4},
            (4.0, 3.0, 5.0),
            (5.0, -2.0, 12.0),
            (8.0, 5.0, 11.0),
            selected_comparator="distilled_readable_i32",
            selected_inc_ci=(4.0, 2.0, 6.0),
        )
        self.assertEqual(v_wide_dir["verdict"], "INCONCLUSIVE")
        self.assertFalse(v_wide_dir["nn_beats_both_readable_ci"])
        self.assertFalse(v_wide_dir["reopen_2026_12_08_prescreen"])

    def test_reversed_val_test_comparator_consistency(self):
        agree = {"top1_agreement_pct": 65.0, "pairwise_agreement_pct": 65.0, "pairwise_diff_r2": 0.4}
        # Validation prefers direct over distilled, while test flips to distilled > direct.
        comp = mod.select_readable_comparator({"policy_lift_pp": 6.0}, {"policy_lift_pp": 2.0})
        self.assertEqual(comp, "direct_readable_i32")

        # Direct +1, distilled +5, neural +9: headline point (+8) and CI ([+7, +9]) must both use direct.
        v_rep = mod.compute_distillation_verdict(
            {"policy_lift_pp": 1.0, "components": 24},
            {"policy_lift_pp": 9.0, "components": 24},
            {"policy_lift_pp": 5.0, "components": 24},
            agree,
            (4.0, 3.0, 5.0),
            (8.0, 7.0, 9.0),
            (9.0, 7.0, 11.0),
            selected_comparator=comp,
            selected_inc_ci=(1.0, 0.2, 1.8),
        )
        self.assertEqual(v_rep["val_selected_readable_comparator"], "direct_readable_i32")
        self.assertEqual(v_rep["selected_readable_lift_pp"], 1.0)
        self.assertEqual(v_rep["neural_over_selected_readable_pp"], 8.0)
        self.assertEqual(v_rep["neural_vs_selected_readable_ci95_pp"], [8.0, 7.0, 9.0])
        self.assertTrue(v_rep["nn_beats_both_readable_ci"])
        self.assertIn("+8.00 pp", v_rep["recommendation"])
        self.assertIn("[+7.00, +9.00]", v_rep["recommendation"])
        self.assertIn("direct_readable_i32", v_rep["recommendation"])
        self.assertNotIn("+4.00 pp", v_rep["recommendation"])

        # Reopen threshold uses the validation-selected comparator (8.5 >= 5.0 even though nl - stl = 4.5 < 5.0).
        v_reopen = mod.compute_distillation_verdict(
            {"policy_lift_pp": 1.0, "components": 24},
            {"policy_lift_pp": 9.5, "components": 24},
            {"policy_lift_pp": 5.0, "components": 24},
            agree,
            (4.5, 3.5, 5.5),
            (8.5, 7.5, 9.5),
            (9.5, 7.5, 11.5),
            selected_comparator=comp,
            reopen_gain_pp=5.0,
            selected_inc_ci=(1.0, 0.2, 1.8),
        )
        self.assertEqual(v_reopen["verdict"], "OFFLINE_PRESCREEN_REOPEN_CANDIDATE")
        self.assertTrue(v_reopen["reopen_2026_12_08_prescreen"])
        self.assertTrue(v_reopen["nn_beats_both_readable_ci"])
        self.assertEqual(v_reopen["neural_over_selected_readable_pp"], 8.5)
        self.assertEqual(v_reopen["neural_vs_selected_readable_ci95_pp"], [8.5, 7.5, 9.5])
        self.assertIn("+8.50 pp", v_reopen["recommendation"])
        self.assertIn("[+7.50, +9.50]", v_reopen["recommendation"])

        # Separate requirement: if neural fails CI vs distilled, nn_beats_both_readable_ci blocks reopen
        # while headline point/CI still consistently report the validation-selected direct comparator.
        v_blocked = mod.compute_distillation_verdict(
            {"policy_lift_pp": 1.0, "components": 24},
            {"policy_lift_pp": 9.5, "components": 24},
            {"policy_lift_pp": 5.0, "components": 24},
            agree,
            (4.5, -0.5, 9.5),
            (8.5, 7.5, 9.5),
            (9.5, 7.5, 11.5),
            selected_comparator=comp,
            reopen_gain_pp=5.0,
            selected_inc_ci=(1.0, 0.2, 1.8),
        )
        self.assertFalse(v_blocked["nn_beats_both_readable_ci"])
        self.assertFalse(v_blocked["reopen_2026_12_08_prescreen"])
        self.assertEqual(v_blocked["verdict"], "INCONCLUSIVE")
        self.assertEqual(v_blocked["neural_over_selected_readable_pp"], 8.5)
        self.assertEqual(v_blocked["neural_vs_selected_readable_ci95_pp"], [8.5, 7.5, 9.5])

        # KEEP_READABLE on reversed ordering also uses selected direct comparator consistently.
        v_keep = mod.compute_distillation_verdict(
            {"policy_lift_pp": 2.0, "components": 24},
            {"policy_lift_pp": 3.5, "components": 24},
            {"policy_lift_pp": 5.0, "components": 24},
            agree,
            (-1.5, -2.5, -0.5),
            (1.5, 0.5, 2.5),
            (3.5, 2.0, 5.0),
            selected_comparator=comp,
            reopen_gain_pp=3.0,
            selected_inc_ci=(2.0, 0.8, 3.2),
        )
        self.assertEqual(v_keep["verdict"], "KEEP_READABLE")
        self.assertEqual(v_keep["neural_over_selected_readable_pp"], 1.5)
        self.assertEqual(v_keep["neural_vs_selected_readable_ci95_pp"], [1.5, 0.5, 2.5])
        self.assertIn("+1.50 pp", v_keep["recommendation"])
        self.assertIn("[+0.50, +2.50]", v_keep["recommendation"])

        with self.assertRaises(ValueError):
            mod.compute_distillation_verdict(
                {"policy_lift_pp": 1.0, "components": 24},
                {"policy_lift_pp": 2.0, "components": 24},
                {"policy_lift_pp": 1.0, "components": 24},
                agree, (1.0, 0.0, 2.0), (1.0, 0.0, 2.0),
                selected_comparator="unknown_model",
            )

    def test_interaction_signal_monotone_and_diverged_loss(self):
        self.assertEqual(mod.rust_div_i64(-1023, 1024), 0)
        self.assertEqual(mod.rust_div_i64(-1024, 1024), -1)
        ds = _make_interaction_dataset(n_games=30, seed=11)
        i_fr, i_wa = mod.ALLOWED_FEATURES.index("f_strike_force_ratio"), mod.ALLOWED_FEATURES.index("f_strike_walls")
        n_f = len(mod.ALLOWED_FEATURES)
        w1 = [[0.0] * n_f for _ in range(2)]
        w1[0][i_fr], w1[0][i_wa], w1[1][i_fr], w1[1][i_wa] = 1.0, -1.0, -1.0, 1.0
        exp = mod.quantize_mlp_weights(
            [(w1, [0.0, 0.0], True), ([[1.0, 1.0], [0.0, 0.0]], [0.0, 0.0], True), ([[2.0, 0.0]], [-0.5], False)],
            mod.ALLOWED_FEATURES, [], 0, 0, [r.features_i32 for r in ds.rows[:4]],
        )
        nn_s = [mod.eval_quantized_mlp_i64(exp, r.features_i32) for r in ds.rows]
        rd = {"feat_scale": mod.FEAT_SCALE, "feature_names": list(mod.ALLOWED_FEATURES), "weights": [0] * n_f}
        with self.assertRaises(ValueError):
            mod.eval_readable_i64({**rd, "weights": [0] * (n_f - 1)}, ds.rows[0].features_i32)
        lin_s = [mod.eval_readable_i64(rd, r.features_i32)[0] for r in ds.rows]
        m_nn, m_lin = mod.evaluate_ranker_scores(ds, nn_s), mod.evaluate_ranker_scores(ds, lin_s)
        ci = mod.cluster_bootstrap_diff_ci(ds, nn_s, lin_s, n_boot=200, seed=11)
        ci_inc = mod.cluster_bootstrap_diff_ci(ds, nn_s, None, n_boot=200, seed=12)
        v = mod.compute_distillation_verdict(
            m_lin, m_nn, m_lin, mod.teacher_student_agreement(ds, nn_s, lin_s), ci, ci, ci_inc,
            selected_comparator="distilled_readable_i32",
        )
        self.assertEqual(v["verdict"], "OFFLINE_PRESCREEN_REOPEN_CANDIDATE")
        self.assertGreater(ci[1], 3.0)

        self.assertEqual(len(mod.parse_monotone_spec("strike:f_strike_force_ratio:+,defend:f_defend_home_threat:+", mod.ALLOWED_FEATURES)), 2)
        with self.assertRaises(ValueError):
            mod.parse_monotone_spec("defend:f_strike_force_ratio:+", mod.ALLOWED_FEATURES)
        for bad_loss in (float("nan"), float("inf")):
            with self.assertRaises(RuntimeError):
                mod.check_training_health(bad_loss)
        with self.assertRaises(RuntimeError):
            mod.check_training_health(0.5, float("inf"))

    @unittest.skipUnless(mod.HAS_TORCH, "PyTorch not installed in this environment")
    def test_torch_eval_mode_disables_dropout_deterministically(self):
        mod.torch.manual_seed(17)
        model = mod.build_mlp_module(len(mod.ALLOWED_FEATURES), 16, 8, dropout=0.5)
        x = mod.torch.randn(32, len(mod.ALLOWED_FEATURES))
        model.train()
        self.assertTrue(model.drop.training)
        model.eval()
        self.assertFalse(model.drop.training)
        with mod.torch.no_grad():
            out1 = model(x)
            out2 = model(x)
        self.assertTrue(mod.torch.equal(out1, out2))

        # End-to-end train_mlp_torch with dropout=0.5 must evaluate identical test rows identically.
        ds = _make_interaction_dataset(n_games=18, seed=29)
        tr, va, _ = mod.split_train_val_test(ds, val_frac=0.2, test_frac=0.2, split_seed=1337)
        n_f = len(mod.ALLOWED_FEATURES)
        dup_feats = [tuple((i * 137 + j * 31) % 1000 for j in range(n_f)) for i in range(4)]
        te_rows: list[mod.CandidateRow] = []
        for g_idx, gid in enumerate(("dup_a", "dup_b")):
            te_rows.append(mod.CandidateRow(gid, 9900 + g_idx, "selfplay", 20, 0, "", "continue", -1, (0,) * n_f, 0.0, 0.0, 0.0))
            for tid, fv in enumerate(dup_feats):
                te_rows.append(mod.CandidateRow(gid, 9900 + g_idx, "selfplay", 20, 0, "", "strike", tid, fv, 0.1, 0.1, 0.1))
        te_dup = mod.build_dataset(te_rows, mod.ALLOWED_FEATURES)
        cfg = {**mod.DEFAULT_CONFIG, "hidden": [16, 8], "epochs": 6, "dropout": 0.5, "seed": 29}
        _, _, te_fl, _ = mod.train_mlp_torch(tr, va, te_dup, cfg, [])
        half = len(te_fl) // 2
        for a, b in zip(te_fl[:half], te_fl[half:]):
            self.assertAlmostEqual(a, b, places=5)

    @unittest.skipUnless(mod.HAS_TORCH, "PyTorch not installed in this environment")
    def test_torch_pipeline_interaction_monotone_and_divergence(self):
        ds = _make_interaction_dataset(n_games=36, seed=23)
        tr, va, te = mod.split_train_val_test(ds, val_frac=0.2, test_frac=0.2, split_seed=1337)
        mono = mod.parse_monotone_spec("defend:f_defend_home_threat:+", tr.feature_names)
        rep, nn_exp, _ = mod.run_pipeline(tr, va, te, {"hidden": [16, 8], "epochs": 35, "seed": 23, "n_boot": 100}, mono)
        self.assertTrue(rep["splits"]["leak_free_verified"])
        self.assertEqual(rep["verification"]["monotone_check"]["violations"], 0)
        self.assertGreater(rep["models"]["neural_challenger_i32"]["policy_lift_pp"], 10.0)
        self.assertGreater(len(nn_exp["golden"]), 0)
        with self.assertRaises(RuntimeError):
            mod.run_pipeline(tr, va, te, {"hidden": [8, 4], "epochs": 3, "lr": 1e200, "seed": 23}, [])

    def test_shared_cross_language_golden_vectors(self):
        # Shared cross-language golden vectors matching Rust `crates/ai/src/op_ranker.rs::tests`
        # and Python `tools/sim/test_fit_op_ranker.py::test_shared_cross_language_golden_vectors`.
        fnames = list(mod.ALLOWED_FEATURES)
        n = len(fnames)
        self.assertEqual(n, 23)

        def eval_vec(feats: list[int], weights: list[int], bias: int = 0) -> tuple[int, list[tuple[str, int]]]:
            rd = {"feat_scale": mod.FEAT_SCALE, "feature_names": fnames, "weights": weights, "bias": bias}
            total, terms = mod.eval_readable_i64(rd, feats)
            self.assertEqual(sum(v for _, v in terms), total)
            return total, terms

        # 1. Ten 999s with +1 -> sum-then-divide = +9, terms = [("rounding", 9)].
        f1 = [999] * 10 + [0] * (n - 10)
        w1 = [1] * 10 + [0] * (n - 10)
        s1, t1 = eval_vec(f1, w1)
        self.assertEqual(s1, 9)
        self.assertEqual(t1, [("rounding", 9)])

        # 2. Ten 999s with -1 -> sum-then-divide = -9, terms = [("rounding", -9)].
        w2 = [-1] * 10 + [0] * (n - 10)
        s2, t2 = eval_vec(f1, w2)
        self.assertEqual(s2, -9)
        self.assertEqual(t2, [("rounding", -9)])

        # 3. Expand [1000, 1999, 501] with [-2, 1, 2] -> +1 with ("rounding", 1).
        f3, w3 = [0] * n, [0] * n
        f3[2], f3[20], f3[21] = 1000, 1999, 501
        w3[2], w3[20], w3[21] = -2, 1, 2
        s3, t3 = eval_vec(f3, w3)
        self.assertEqual(s3, 1)
        self.assertEqual(
            t3,
            [("f_op_is_expand", -2), ("f_expand_cities_gap", 1), ("f_expand_home_threat", 1), ("rounding", 1)],
        )

        # 4. Defend negative truncation toward zero + explicit bias: -20, no rounding term.
        f4, w4 = [0] * n, [0] * n
        f4[1], f4[17] = 1000, 750
        w4[1], w4[17] = -3, -1
        s4, t4 = eval_vec(f4, w4, bias=-17)
        self.assertEqual(s4, -20)
        self.assertEqual(t4, [("bias", -17), ("f_op_is_defend", -3)])

        # 5. Full 23-feature mixed-sign Strike vector -> 353, with ("rounding", -1).
        f5 = [
            1000, 0, 0, 1000, 1375, 400, 500, -333, 1250, 250, 760, 420,
            1000, 650, 600, 1000, 500, 0, 0, 0, 0, 0, 0,
        ]
        w5 = [
            120, -45, 30, -80, 215, -175, -90, 140, 55, -110, 85, -130,
            95, -60, 75, 40, -25, 110, -65, 90, -50, -70, 35,
        ]
        s5, t5 = eval_vec(f5, w5)
        self.assertEqual(s5, 353)
        self.assertEqual(t5[-1], ("rounding", -1))

        # 6. Large i64 accumulator preventing i32 overflow: 4_000_025.
        f6, w6 = [0] * n, [0] * n
        f6[2], f6[20] = 1000, 1000
        w6[2], w6[20] = 2_000_000, 2_000_000
        s6, t6 = eval_vec(f6, w6, bias=25)
        self.assertEqual(s6, 4_000_025)
        self.assertEqual(t6, [("bias", 25), ("f_op_is_expand", 2_000_000), ("f_expand_cities_gap", 2_000_000)])

        # 7. Exact i64 boundary vector (turn-200 Expand with i32::MAX bias and weights):
        # 2_147_483_647 + (2_147_483_647 * 1000 + 2_147_483_647 * 1000) / 1000 = 6_442_450_941.
        f7, w7 = [0] * n, [0] * n
        f7[2], f7[22] = 1000, 1000
        w7[2], w7[22] = 2_147_483_647, 2_147_483_647
        s7, t7 = eval_vec(f7, w7, bias=2_147_483_647)
        self.assertEqual(s7, 6_442_450_941)
        self.assertEqual(
            t7,
            [("bias", 2_147_483_647), ("f_op_is_expand", 2_147_483_647), ("f_expand_turn_phase", 2_147_483_647)],
        )

        # 8. Shared intercept winner parity (Continue vs Expand with bias=10, w[2]=-5):
        # Continue scores 10, Expand scores 5 -> Continue wins (matching Rust & fit_op_ranker.py).
        f_cont = [0] * n
        f_exp = [0] * n
        f_exp[2] = 1000
        w8 = [0] * n
        w8[2] = -5
        sc_cont, tc_cont = eval_vec(f_cont, w8, bias=10)
        sc_exp, tc_exp = eval_vec(f_exp, w8, bias=10)
        self.assertEqual(sc_cont, 10)
        self.assertEqual(tc_cont, [("bias", 10)])
        self.assertEqual(sc_exp, 5)
        self.assertEqual(tc_exp, [("bias", 10), ("f_op_is_expand", -5)])
        self.assertGreater(sc_cont, sc_exp)
        chosen_idx = max([0, 1], key=lambda i: ([sc_cont, sc_exp][i], -i))
        self.assertEqual(chosen_idx, 0)  # Continue wins over Expand


if __name__ == "__main__":
    unittest.main()
