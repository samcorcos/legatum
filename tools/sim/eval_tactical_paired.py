#!/usr/bin/env python3
"""Reproducible single-commit paired by-match evaluator for #1122 Step 2a.

Runs `hard`, `jt`, `storm`, and frozen Gen 4 (INT8) on ONE single Rules-120 commit,
writes snapshot manifests with `source_match_id`, computes discordant capture counts,
95% cluster-bootstrap confidence intervals grouped by `source_match_id`, and passivity
metrics (`attacks_declined`, `turns_no_attack`), and evaluates Fable's pre-stated bar:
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


def run_gen4_eval(env_bin: str, weights_path: str, n_eval: int, seed: int, mode: str, quantize_int8: bool = True):
    device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    model = EntityAttentionPolicy(feat_dim=24, d_model=64, nlayers=2).to(device)
    model.load_state_dict(torch.load(weights_path, map_location=device))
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


def cluster_paired_compare(rows_a: list[dict], rows_b: list[dict], n_boot: int = 5000, rng_seed: int = 42):
    """Compare policy A vs baseline B paired by idx, clustered by source_match_id."""
    by_idx_b = {r["idx"]: r for r in rows_b}
    clusters = defaultdict(list)
    a_only_cap, b_only_cap, both_cap = 0, 0, 0
    for ra in rows_a:
        rb = by_idx_b[ra["idx"]]
        ca, cb = int(ra["captured"]), int(rb["captured"])
        if ca and not cb:
            a_only_cap += 1
        elif cb and not ca:
            b_only_cap += 1
        elif ca and cb:
            both_cap += 1
        clusters[ra["source_match_id"]].append((ca - cb, ra["net_exchange"] - rb["net_exchange"]))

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
    ap.add_argument("--n-synth", type=int, default=256)
    ap.add_argument("--n-real", type=int, default=128)
    ap.add_argument("--synth-seed", type=int, default=900001)
    ap.add_argument("--real-seed", type=int, default=600001)
    ap.add_argument("--out-dir", required=True)
    args = ap.parse_args()

    os.makedirs(args.out_dir, exist_ok=True)
    weights_sha256 = hashlib.sha256(open(args.weights, "rb").read()).hexdigest()
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()

    report = {"commit": commit, "weights_sha256": weights_sha256, "suites": {}}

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

        by_policy = defaultdict(list)
        with open(base_jsonl) as f:
            for line in f:
                r = json.loads(line)
                by_policy[r["policy"]].append(r)

        print(f"Running {suite} frozen Gen 4 INT8...", flush=True)
        gen4_rows = run_gen4_eval(args.env_bin, args.weights, len(by_policy["hard"]), seed, "real" if is_real else "synth", quantize_int8=True)
        by_policy["gen4_int8"] = gen4_rows

        summaries = {p: summarize_arm(rs) for p, rs in by_policy.items()}
        vs_jt = cluster_paired_compare(gen4_rows, by_policy["jt"])
        vs_hard = cluster_paired_compare(gen4_rows, by_policy["hard"])
        bar_pass = (vs_jt["net_exchange_ci95"][0] > 0.0) and (vs_jt["cap_diff_pp"] >= 0.0)

        report["suites"][suite] = {
            "seed": seed,
            "summaries": summaries,
            "gen4_vs_jt": vs_jt,
            "gen4_vs_hard": vs_hard,
            "fable_step2a_bar_pass": bar_pass,
        }
        print(f"\n=== {suite} SUMMARY (commit {commit[:10]}) ===")
        for p, s in summaries.items():
            print(f"  {p:<10}: cap={s['capture_rate_pct']:5.2f}% ({s['captures']}/{s['n']}), loss={s['mean_own_loss']:5.1f}, kill={s['mean_enemy_kill']:5.1f}, net={s['net_exchange']:+6.1f}, declined={s['attacks_declined_pct']:4.1f}%, no_atk_turns={s['mean_turns_no_attack']:.2f}")
        print(f"  Gen4 vs jt  (clustered by {vs_jt['n_source_matches']} matches): cap={vs_jt['cap_diff_pp']:+.2f} pp {vs_jt['cap_ci95_pp']} (disc +{vs_jt['a_only_captured']}/-{vs_jt['b_only_captured']}), net={vs_jt['net_exchange_diff']:+.1f} {vs_jt['net_exchange_ci95']}")
        print(f"  Fable Step 2a Bar (ex_ci_lo > 0 & cap >= jt): {'PASS' if bar_pass else 'FAIL'}\n")

    out_path = os.path.join(args.out_dir, "step2a_paired_report.json")
    with open(out_path, "w") as f:
        json.dump(report, f, indent=2)
    print(f"Saved paired report to {out_path}")


if __name__ == "__main__":
    main()
