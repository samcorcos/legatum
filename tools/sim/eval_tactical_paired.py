#!/usr/bin/env python3
"""Reproducible single-commit paired by-match evaluator for #1122 Step 2a.

Requires PyTorch >= 2.0 (uses `torch.load(..., weights_only=True)` after verifying the
published SHA-256 digest of the frozen checkpoint).

Runs `hard`, `jt`, `storm`, and frozen Gen 4 (INT8) on ONE single Rules-120 commit,
writes snapshot manifests with `source_match_id`, strictly validates per-snapshot pairing
across every arm, emits compact `by_source_match` paired rows + discordant capture counts +
95% cluster-bootstrap CIs grouped by `source_match_id` + passivity metrics, and checks
Fable's pre-stated bar:
  - Net exchange 95% CI over `jt` excludes zero (lower bound > 0)
  - Captures are not below `jt`
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
from collections import defaultdict

import numpy as np
import torch

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from train_tactical_ppo import EntityAttentionPolicy, RustBatchedEnv

FROZEN_GEN4_SHA256 = "28fa6ff8f1d5516dc73540cd143d2133f83810d7b87e52ddc3858881181919fe"


def sha256_file(path: str) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def run_gen4_eval(
    env_bin: str,
    weights_path: str,
    expected_sha256: str,
    n_eval: int,
    seed: int,
    mode: str,
    quantize_int8: bool = True,
    device_name: str = "cpu",
):
    actual_sha256 = sha256_file(weights_path)
    if expected_sha256 and actual_sha256 != expected_sha256:
        raise ValueError(
            f"Checkpoint digest mismatch for {weights_path}: got {actual_sha256}, expected {expected_sha256}"
        )
    if device_name == "auto":
        device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    else:
        device = torch.device(device_name)
    model = EntityAttentionPolicy(feat_dim=24, d_model=64, nlayers=2).to(device)
    model.load_state_dict(torch.load(weights_path, map_location=device, weights_only=True))
    if quantize_int8:
        with torch.no_grad():
            for p in model.parameters():
                if p.ndim >= 2:
                    scale = p.abs().max() / 127.0
                    if scale > 0:
                        p.copy_(torch.round(p / scale) * scale)
    model.eval()

    env = RustBatchedEnv(env_bin, n_eval, seed=seed, is_eval=True, mode=mode)
    ents, emask, own_slots, amasks = env.reset()
    finished = np.zeros(n_eval, dtype=np.bool_)
    final_infos = np.zeros((n_eval, 6), dtype=np.float32)
    for _ in range(12):
        if np.all(finished):
            break
        with torch.no_grad():
            logits, _, _ = model(
                torch.tensor(ents, dtype=torch.float32, device=device),
                torch.tensor(emask, dtype=torch.uint8, device=device),
                torch.tensor(own_slots, dtype=torch.long, device=device),
                torch.tensor(amasks, dtype=torch.uint8, device=device),
            )
            actions = logits.argmax(dim=-1).cpu().numpy().astype(np.uint8)
        (ents, emask, own_slots, amasks), _, dones, infos = env.step(actions)
        newly_done = (~finished) & (dones > 0)
        final_infos[newly_done] = infos[newly_done]
        finished |= newly_done
    final_infos[~finished] = infos[~finished]
    env.close()

    rows = []
    suite = "REAL" if mode == "real" else "SYNTH"
    for i in range(n_eval):
        cap = bool(final_infos[i, 0] > 0.5)
        turns = int(round(final_infos[i, 1]))
        loss = int(round(final_infos[i, 2]))
        kill = int(round(final_infos[i, 3]))
        no_atk = int(round(final_infos[i, 4]))
        src_match = int(round(final_infos[i, 5]))
        rows.append({
            "suite": suite,
            "policy": "gen4_int8" if quantize_int8 else "gen4_fp32",
            "idx": i,
            "source_match_id": src_match,
            "captured": cap,
            "turns": turns,
            "own_loss": loss,
            "enemy_kill": kill,
            "net_exchange": kill - loss,
            "turns_no_attack": no_atk,
            "attacks_declined": int(no_atk == turns),
        })
    return rows


def validate_paired_rows(by_policy: dict[str, list[dict]], manifest: list[dict]):
    """Strictly verify every arm has identical length, unique idx, and matching source_match_id."""
    expected = {int(m["idx"]): int(m["source_match_id"]) for m in manifest}
    if len(expected) != len(manifest):
        raise ValueError("Duplicate idx in snapshot manifest")
    for policy, rows in by_policy.items():
        if len(rows) != len(expected):
            raise ValueError(f"Policy {policy} has {len(rows)} rows, expected {len(expected)}")
        seen = set()
        for r in rows:
            idx = int(r["idx"])
            src = int(r["source_match_id"])
            if idx in seen:
                raise ValueError(f"Policy {policy} has duplicate idx={idx}")
            seen.add(idx)
            if idx not in expected:
                raise ValueError(f"Policy {policy} has unexpected idx={idx}")
            if src != expected[idx]:
                raise ValueError(
                    f"Policy {policy} idx={idx} source_match_id mismatch: {src} != {expected[idx]}"
                )


def build_by_source_match(by_policy: dict[str, list[dict]]) -> list[dict]:
    """Emit compact per-source-match paired captures and exchange deltas."""
    idx_maps = {p: {int(r["idx"]): r for r in rows} for p, rows in by_policy.items()}
    grouped = defaultdict(list)
    for r in by_policy["hard"]:
        grouped[int(r["source_match_id"])].append(int(r["idx"]))

    out = []
    for match_id in sorted(grouped.keys()):
        idxs = sorted(grouped[match_id])
        g4_caps = sum(int(idx_maps["gen4_int8"][i]["captured"]) for i in idxs)
        jt_caps = sum(int(idx_maps["jt"][i]["captured"]) for i in idxs)
        hd_caps = sum(int(idx_maps["hard"][i]["captured"]) for i in idxs)
        g4_only = sum(1 for i in idxs if idx_maps["gen4_int8"][i]["captured"] and not idx_maps["jt"][i]["captured"])
        jt_only = sum(1 for i in idxs if idx_maps["jt"][i]["captured"] and not idx_maps["gen4_int8"][i]["captured"])
        g4_ex = sum(idx_maps["gen4_int8"][i]["net_exchange"] for i in idxs)
        jt_ex = sum(idx_maps["jt"][i]["net_exchange"] for i in idxs)
        hd_ex = sum(idx_maps["hard"][i]["net_exchange"] for i in idxs)
        out.append({
            "source_match_id": match_id,
            "n_pos": len(idxs),
            "hard_caps": hd_caps,
            "jt_caps": jt_caps,
            "gen4_caps": g4_caps,
            "gen4_only_vs_jt": g4_only,
            "jt_only_vs_gen4": jt_only,
            "hard_net_sum": hd_ex,
            "jt_net_sum": jt_ex,
            "gen4_net_sum": g4_ex,
            "gen4_minus_jt_net_mean": round((g4_ex - jt_ex) / len(idxs), 1),
        })
    return out


def cluster_paired_compare(rows_a: list[dict], rows_b: list[dict], n_boot: int = 5000, rng_seed: int = 42):
    """Compare policy A vs baseline B paired by idx, clustered by source_match_id."""
    if len(rows_a) != len(rows_b):
        raise ValueError(f"Mismatched row counts: {len(rows_a)} vs {len(rows_b)}")
    by_idx_b = {int(r["idx"]): r for r in rows_b}
    if len(by_idx_b) != len(rows_b):
        raise ValueError("Duplicate idx in baseline rows")
    clusters = defaultdict(list)
    both_atk_clusters = defaultdict(list)
    a_only_cap, b_only_cap, both_cap = 0, 0, 0
    n_both_attacked = 0
    for ra in rows_a:
        idx = int(ra["idx"])
        if idx not in by_idx_b:
            raise ValueError(f"Missing baseline row for idx={idx}")
        rb = by_idx_b[idx]
        if int(ra["source_match_id"]) != int(rb["source_match_id"]):
            raise ValueError(f"source_match_id mismatch at idx={idx}: {ra['source_match_id']} != {rb['source_match_id']}")
        ca, cb = int(ra["captured"]), int(rb["captured"])
        if ca and not cb:
            a_only_cap += 1
        elif cb and not ca:
            b_only_cap += 1
        elif ca and cb:
            both_cap += 1
        ex_delta = ra["net_exchange"] - rb["net_exchange"]
        clusters[ra["source_match_id"]].append((ca - cb, ex_delta))
        if int(ra["attacks_declined"]) == 0 and int(rb["attacks_declined"]) == 0:
            n_both_attacked += 1
            both_atk_clusters[ra["source_match_id"]].append(ex_delta)

    keys = sorted(clusters.keys())
    cluster_cap = np.array([np.mean([x[0] for x in clusters[k]]) for k in keys], dtype=np.float64)
    cluster_ex = np.array([np.mean([x[1] for x in clusters[k]]) for k in keys], dtype=np.float64)
    weights = np.array([len(clusters[k]) for k in keys], dtype=np.float64)

    rng = np.random.default_rng(rng_seed)
    m = len(keys)
    idx = rng.integers(0, m, size=(n_boot, m))
    w_s = weights[idx]
    w_sum = w_s.sum(axis=1)
    boot_cap = (cluster_cap[idx] * w_s).sum(axis=1) / w_sum * 100.0
    boot_ex = (cluster_ex[idx] * w_s).sum(axis=1) / w_sum

    cap_diff = float(np.sum(cluster_cap * weights) / np.sum(weights) * 100.0)
    ex_diff = float(np.sum(cluster_ex * weights) / np.sum(weights))

    ba_keys = sorted(both_atk_clusters.keys())
    if ba_keys:
        ba_ex = np.array([np.mean(both_atk_clusters[k]) for k in ba_keys], dtype=np.float64)
        ba_w = np.array([len(both_atk_clusters[k]) for k in ba_keys], dtype=np.float64)
        ba_idx = rng.integers(0, len(ba_keys), size=(n_boot, len(ba_keys)))
        ba_ws = ba_w[ba_idx]
        boot_ba = (ba_ex[ba_idx] * ba_ws).sum(axis=1) / ba_ws.sum(axis=1)
        ba_diff = float(np.sum(ba_ex * ba_w) / np.sum(ba_w))
        ba_ci = [round(float(np.percentile(boot_ba, 2.5)), 1), round(float(np.percentile(boot_ba, 97.5)), 1)]
    else:
        ba_diff = 0.0
        ba_ci = [0.0, 0.0]

    return {
        "n_positions": len(rows_a),
        "n_source_matches": m,
        "both_captured": both_cap,
        "a_only_captured": a_only_cap,
        "b_only_captured": b_only_cap,
        "cap_diff_pp": round(cap_diff, 2),
        "cap_ci95_pp": [round(float(np.percentile(boot_cap, 2.5)), 2), round(float(np.percentile(boot_cap, 97.5)), 2)],
        "net_exchange_diff": round(ex_diff, 1),
        "net_exchange_ci95": [round(float(np.percentile(boot_ex, 2.5)), 1), round(float(np.percentile(boot_ex, 97.5)), 1)],
        "n_both_attacked": n_both_attacked,
        "n_both_attacked_matches": len(ba_keys),
        "both_attacked_net_exchange_diff": round(ba_diff, 1),
        "both_attacked_net_exchange_ci95": ba_ci,
    }


def summarize_arm(rows: list[dict]):
    n = max(1, len(rows))
    caps = sum(1 for r in rows if r["captured"])
    return {
        "n": len(rows),
        "captures": caps,
        "capture_rate_pct": round(100.0 * caps / n, 2),
        "mean_own_loss": round(sum(r["own_loss"] for r in rows) / n, 1),
        "mean_enemy_kill": round(sum(r["enemy_kill"] for r in rows) / n, 1),
        "net_exchange": round(sum(r["net_exchange"] for r in rows) / n, 1),
        "attacks_declined_pct": round(100.0 * sum(r["attacks_declined"] for r in rows) / n, 2),
        "mean_turns_no_attack": round(sum(r["turns_no_attack"] for r in rows) / n, 2),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--env-bin", required=True)
    ap.add_argument("--weights", required=True)
    ap.add_argument("--expected-sha256", default=FROZEN_GEN4_SHA256)
    ap.add_argument("--device", default="cpu", choices=["cpu", "cuda", "auto"])
    ap.add_argument("--n-synth", type=int, default=256)
    ap.add_argument("--n-real", type=int, default=512)
    ap.add_argument("--synth-seed", type=int, default=1900001)
    ap.add_argument("--real-seed", type=int, default=1200001)
    ap.add_argument("--out-dir", required=True)
    args = ap.parse_args()

    # Enforce strict disjointness from training & checkpoint-selection seed ranges:
    # - Training mix/synth starts at 100001; selection synth uses 900001..900256.
    # - Training real pool offsets by +500000 (600001..600256); selection real uses 600001..600032.
    TRAIN_SEL_SYNTH_MAX = 999999
    TRAIN_SEL_REAL_MAX = 999999
    if args.synth_seed <= TRAIN_SEL_SYNTH_MAX:
        raise ValueError(
            f"--synth-seed={args.synth_seed} overlaps training/selection range (<={TRAIN_SEL_SYNTH_MAX}); use >= 1000000"
        )
    if args.real_seed <= TRAIN_SEL_REAL_MAX:
        raise ValueError(
            f"--real-seed={args.real_seed} overlaps training/selection range (<={TRAIN_SEL_REAL_MAX}); use >= 1000000"
        )

    os.makedirs(args.out_dir, exist_ok=True)
    weights_sha256 = sha256_file(args.weights)
    env_bin_sha256 = sha256_file(args.env_bin)
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()

    resolved_device = "cuda" if (args.device == "auto" and torch.cuda.is_available()) else ("cpu" if args.device == "auto" else args.device)
    report = {
        "commit": commit,
        "env_bin_sha256": env_bin_sha256,
        "weights_sha256": weights_sha256,
        "pytorch_version": torch.__version__,
        "device": resolved_device,
        "disjointness_check": {
            "excluded_train_selection_real_range": [600001, TRAIN_SEL_REAL_MAX],
            "excluded_train_selection_synth_range": [100001, TRAIN_SEL_SYNTH_MAX],
            "suites": {},
            "all_disjoint": True,
        },
        "suites": {},
    }

    for suite, is_real, n_eval, seed in [
        ("SYNTH", False, args.n_synth, args.synth_seed),
        ("REAL", True, args.n_real, args.real_seed),
    ]:
        base_jsonl = os.path.join(args.out_dir, f"{suite.lower()}_baselines.jsonl")
        manifest_path = os.path.join(args.out_dir, f"{suite.lower()}_manifest.json")
        cmd = [
            args.env_bin, "--eval-baselines",
            "--n", str(n_eval), "--seed", str(seed),
            "--out-jsonl", base_jsonl,
            "--out-manifest", manifest_path,
        ]
        if is_real:
            cmd.append("--real")
        print(f"Running {suite} baselines ({n_eval} positions, seed={seed})...", flush=True)
        subprocess.run(cmd, check=True)

        manifest = json.load(open(manifest_path))
        by_policy = defaultdict(list)
        with open(base_jsonl) as f:
            for line in f:
                r = json.loads(line)
                by_policy[r["policy"]].append(r)

        print(f"Running {suite} frozen Gen 4 INT8...", flush=True)
        gen4_rows = run_gen4_eval(
            args.env_bin,
            args.weights,
            args.expected_sha256,
            len(by_policy["hard"]),
            seed,
            "real" if is_real else "synth",
            quantize_int8=True,
            device_name=resolved_device,
        )
        by_policy["gen4_int8"] = gen4_rows
        validate_paired_rows(by_policy, manifest)

        match_ids = sorted({int(m["source_match_id"]) for m in manifest})
        excluded_max = TRAIN_SEL_REAL_MAX if is_real else TRAIN_SEL_SYNTH_MAX
        suite_disjoint = bool(match_ids) and (min(match_ids) > excluded_max)
        if not suite_disjoint:
            raise ValueError(
                f"{suite} match IDs [{min(match_ids)}, {max(match_ids)}] overlap training/selection (<={excluded_max})"
            )
        report["disjointness_check"]["suites"][suite] = {
            "min_source_match_id": min(match_ids),
            "max_source_match_id": max(match_ids),
            "n_unique_matches": len(match_ids),
            "disjoint": suite_disjoint,
        }

        summaries = {p: summarize_arm(rs) for p, rs in by_policy.items()}
        vs_jt = cluster_paired_compare(gen4_rows, by_policy["jt"])
        vs_hard = cluster_paired_compare(gen4_rows, by_policy["hard"])
        by_match = build_by_source_match(by_policy)
        bar_pass = (
            (vs_jt["net_exchange_ci95"][0] > 0.0)
            and (vs_jt["cap_diff_pp"] >= 0.0)
            and (vs_jt["both_attacked_net_exchange_diff"] > 0.0)
        )

        report["suites"][suite] = {
            "seed": seed,
            "summaries": summaries,
            "gen4_vs_jt": vs_jt,
            "gen4_vs_hard": vs_hard,
            "by_source_match": by_match,
            "fable_step2a_bar_pass": bar_pass,
        }
        print(f"\n=== {suite} SUMMARY (commit {commit[:10]}) ===")
        for p, s in summaries.items():
            print(f"  {p:<10}: cap={s['capture_rate_pct']:5.2f}% ({s['captures']}/{s['n']}), loss={s['mean_own_loss']:5.1f}, kill={s['mean_enemy_kill']:5.1f}, net={s['net_exchange']:+6.1f}, declined={s['attacks_declined_pct']:4.1f}%, no_atk_turns={s['mean_turns_no_attack']:.2f}")
        print(f"  Gen4 vs jt  (clustered by {vs_jt['n_source_matches']} matches): cap={vs_jt['cap_diff_pp']:+.2f} pp {vs_jt['cap_ci95_pp']} (disc +{vs_jt['a_only_captured']}/-{vs_jt['b_only_captured']}), net={vs_jt['net_exchange_diff']:+.1f} {vs_jt['net_exchange_ci95']}")
        print(f"  Both-attacked subset ({vs_jt['n_both_attacked']} pos / {vs_jt['n_both_attacked_matches']} matches): net={vs_jt['both_attacked_net_exchange_diff']:+.1f} {vs_jt['both_attacked_net_exchange_ci95']}")
        print(f"  Fable Step 2a Bar (ex_ci_lo > 0 & cap >= jt & both_atk > 0): {'PASS' if bar_pass else 'FAIL'}\n")

    out_path = os.path.join(args.out_dir, "step2a_paired_report.json")
    with open(out_path, "w") as f:
        json.dump(report, f, indent=2)
    print(f"Saved paired report to {out_path}")


if __name__ == "__main__":
    main()
