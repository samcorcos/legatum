#!/usr/bin/env python3
"""Curated behavioral gene-pool manifest validator, arm generator, and Holm-Bonferroni evaluator (#1102).

Pure stdlib. Generates schema-1 `AiParams` JSON files (one change per arm) from
`tools/sim/fixtures/gene-pool-pilot.json` and evaluates Stage 1 screening and
Stage 2 Holm-Bonferroni confirmation results against predeclared decision rules.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path
from statistics import NormalDist
from typing import Any

from summarize_matrix import holm_bonferroni_adjust, mcnemar_two_sided_p

REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_MANIFEST = REPO_ROOT / "tools" / "sim" / "fixtures" / "gene-pool-pilot.json"
_STD_NORMAL = NormalDist()


def load_manifest(path: Path = DEFAULT_MANIFEST) -> dict[str, Any]:
    data = json.loads(path.read_text(encoding="utf-8"))
    validate_manifest(data)
    return data


def validate_manifest(data: dict[str, Any]) -> None:
    if data.get("schema") != 1:
        raise ValueError(f"Unsupported gene-pool manifest schema: {data.get('schema')!r}")
    factions = data.get("factions")
    genes = data.get("genes")
    protocol = data.get("protocol")
    if not isinstance(factions, list) or not factions:
        raise ValueError("Manifest must declare a non-empty 'factions' list")
    if not isinstance(genes, list) or not genes:
        raise ValueError("Manifest must declare a non-empty 'genes' list")
    if not isinstance(protocol, dict):
        raise ValueError("Manifest must declare a 'protocol' object")

    seen_factions: set[str] = set()
    for entry in factions:
        fac = entry.get("faction")
        if not isinstance(fac, str) or not fac:
            raise ValueError(f"Invalid faction entry: {entry!r}")
        if fac in seen_factions:
            raise ValueError(f"Duplicate faction in manifest: {fac!r}")
        seen_factions.add(fac)
        rosters = entry.get("rosters")
        if not isinstance(rosters, list) or not rosters:
            raise ValueError(f"Faction {fac!r} must specify explicit rotated rosters")
        for roster in rosters:
            members = [m.strip() for m in str(roster).split(",") if m.strip()]
            if fac not in members:
                raise ValueError(f"Roster {roster!r} for {fac!r} must include {fac!r}")

    seen_genes: set[str] = set()
    for gene in genes:
        name = gene.get("name")
        if not isinstance(name, str) or not name:
            raise ValueError(f"Invalid gene entry: {gene!r}")
        if name in seen_genes:
            raise ValueError(f"Duplicate gene in manifest: {name!r}")
        seen_genes.add(name)
        gmin, gmax = int(gene["min"]), int(gene["max"])
        base, chal = int(gene["baseline"]), int(gene["challenger"])
        if not (gmin <= base <= gmax):
            raise ValueError(f"Gene {name!r}: baseline {base} outside {gmin}..={gmax}")
        if not (gmin <= chal <= gmax):
            raise ValueError(f"Gene {name!r}: challenger {chal} outside {gmin}..={gmax}")
        if base == chal:
            raise ValueError(f"Gene {name!r}: baseline and challenger must differ ({base})")

    s1 = protocol.get("stage1_screen") or {}
    s2 = protocol.get("stage2_confirm") or {}
    if int(s1.get("pairs_per_target_faction", 0)) < 1:
        raise ValueError("protocol.stage1_screen.pairs_per_target_faction must be >= 1")
    min_p = int(s2.get("min_pairs_per_target_faction", 0))
    max_p = int(s2.get("max_pairs_cap", 0))
    if min_p < 1 or max_p < min_p:
        raise ValueError(f"Invalid Stage 2 pair bounds: min={min_p}, cap={max_p}")


def build_arm_params(manifest: dict[str, Any]) -> list[dict[str, Any]]:
    """Generate one-change-per-arm schema-1 AiParams dicts for the faction x gene matrix."""
    arms: list[dict[str, Any]] = []
    for f_entry in manifest["factions"]:
        fac = f_entry["faction"]
        for gene in manifest["genes"]:
            gname = gene["name"]
            chal = int(gene["challenger"])
            base = int(gene["baseline"])
            arm_id = f"{fac.lower()}__{gname}_{chal}"
            arms.append(
                {
                    "arm_id": arm_id,
                    "faction": fac,
                    "gene": gname,
                    "baseline_value": base,
                    "challenger_value": chal,
                    "rosters": list(f_entry["rosters"]),
                    "ai_params": {
                        "schema": 1,
                        "name": arm_id,
                        "source": f"{manifest['id']}:{fac}:{gname}={chal}",
                        "faction_overrides": {fac: {gname: chal}},
                    },
                }
            )
    return arms


def _require_bool(row: dict[str, Any], key: str, arm_id: str) -> bool:
    if key not in row or not isinstance(row[key], bool):
        raise ValueError(f"Arm {arm_id!r}: {key!r} must be an explicit boolean, got {row.get(key)!r}")
    return row[key]


def _require_number(row: dict[str, Any], key: str, arm_id: str) -> float:
    val = row.get(key)
    if isinstance(val, bool) or not isinstance(val, (int, float)) or not math.isfinite(val):
        raise ValueError(f"Arm {arm_id!r}: {key!r} must be a finite number, got {val!r}")
    return float(val)


def _require_nonneg_int(row: dict[str, Any], key: str, arm_id: str) -> int:
    val = row.get(key)
    if isinstance(val, bool) or not isinstance(val, int) or val < 0:
        raise ValueError(f"Arm {arm_id!r}: {key!r} must be a non-negative int, got {val!r}")
    return val


def _parse_seed_range(raw: Any, label: str) -> tuple[int, int]:
    if not isinstance(raw, (list, tuple)) or len(raw) != 2:
        raise ValueError(f"{label}: seed range must be [start, end], got {raw!r}")
    lo, hi = raw[0], raw[1]
    if isinstance(lo, bool) or isinstance(hi, bool) or not isinstance(lo, int) or not isinstance(hi, int):
        raise ValueError(f"{label}: seed bounds must be ints, got {raw!r}")
    if lo < 0 or hi < lo:
        raise ValueError(f"{label}: invalid seed range [{lo}, {hi}]")
    return lo, hi


def _validate_arm_row(
    row: dict[str, Any],
    manifest_arms: dict[str, dict[str, Any]],
    seen: set[str],
) -> tuple[str, int, int, int, float]:
    if not isinstance(row, dict):
        raise ValueError(f"Result row must be an object, got {row!r}")
    arm_id = row.get("arm_id")
    if not isinstance(arm_id, str) or arm_id not in manifest_arms:
        raise ValueError(f"Unknown or undeclared arm_id {arm_id!r} (not in pilot manifest)")
    if arm_id in seen:
        raise ValueError(f"Duplicate result row for arm_id {arm_id!r}")
    seen.add(arm_id)

    expected = manifest_arms[arm_id]
    if row.get("faction") != expected["faction"] or row.get("gene") != expected["gene"]:
        raise ValueError(
            f"Arm {arm_id!r}: faction/gene ({row.get('faction')!r}, {row.get('gene')!r}) "
            f"does not match manifest ({expected['faction']!r}, {expected['gene']!r})"
        )
    pairs = _require_nonneg_int(row, "pairs", arm_id)
    gained = _require_nonneg_int(row, "gained", arm_id)
    lost = _require_nonneg_int(row, "lost", arm_id)
    if gained + lost > pairs:
        raise ValueError(f"Arm {arm_id!r}: discordant flips ({gained}+{lost}) exceed pairs ({pairs})")
    vp_delta = _require_number(row, "vp_share_delta_pp", arm_id)
    return arm_id, pairs, gained, lost, vp_delta


def paired_diff_lower_bound_pp(pairs: int, gained: int, lost: int, alpha_two_sided: float) -> float:
    """Lower bound (pp) of the two-sided Wald CI for paired win-rate difference at alpha_two_sided."""
    if pairs <= 0:
        return -100.0
    if not (0.0 < alpha_two_sided < 1.0):
        raise ValueError(f"alpha_two_sided must be in (0, 1), got {alpha_two_sided!r}")
    diff = (gained - lost) / pairs
    var = ((gained + lost) - ((gained - lost) ** 2) / pairs) / (pairs * pairs)
    se = math.sqrt(max(0.0, var))
    z = _STD_NORMAL.inv_cdf(1.0 - alpha_two_sided / 2.0)
    return (diff - z * se) * 100.0


def evaluate_stage1(manifest: dict[str, Any], results: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Triage Stage 1 screening arms against the predeclared effect-size bar."""
    cfg = manifest["protocol"]["stage1_screen"]
    min_pairs = int(cfg["pairs_per_target_faction"])
    min_delta = float(cfg["min_wr_delta_pp"])
    manifest_arms = {a["arm_id"]: a for a in build_arm_params(manifest)}
    seen: set[str] = set()
    evaluated: list[dict[str, Any]] = []
    for row in results:
        arm_id, pairs, gained, lost, vp_delta = _validate_arm_row(row, manifest_arms, seen)
        wr_delta_pp = (gained - lost) / pairs * 100.0 if pairs > 0 else 0.0
        p_val = mcnemar_two_sided_p(gained, lost)
        if pairs < min_pairs:
            verdict = "INCOMPLETE"
        elif wr_delta_pp >= min_delta and vp_delta >= 0.0:
            verdict = "ADVANCE"
        else:
            verdict = "DROP"
        evaluated.append(
            {
                "arm_id": arm_id,
                "faction": row["faction"],
                "gene": row["gene"],
                "pairs": pairs,
                "gained": gained,
                "lost": lost,
                "wr_delta_pp": wr_delta_pp,
                "vp_share_delta_pp": vp_delta,
                "mcnemar_p": p_val,
                "verdict": verdict,
            }
        )
    return evaluated


def evaluate_stage2(
    manifest: dict[str, Any],
    finalists: list[dict[str, Any]],
    *,
    stage1_finalist_ids: list[str],
    stage1_seed_range: tuple[int, int] | list[int],
) -> dict[str, Any]:
    """Evaluate Stage 2 confirmation finalists with Holm-Bonferroni CI lower bound and guards."""
    if not isinstance(finalists, list) or not finalists:
        raise ValueError("Stage 2 finalists list must be non-empty")
    if not isinstance(stage1_finalist_ids, list) or not stage1_finalist_ids:
        raise ValueError("stage1_finalist_ids is required and must be a non-empty list of arm IDs")
    s1_bounds = _parse_seed_range(stage1_seed_range, "stage1_seed_range")

    cfg = manifest["protocol"]["stage2_confirm"]
    s1_min_pairs = int(manifest["protocol"]["stage1_screen"]["pairs_per_target_faction"])
    s1_span = s1_bounds[1] - s1_bounds[0] + 1
    if s1_span < s1_min_pairs:
        raise ValueError(
            f"stage1_seed_range {list(s1_bounds)} covers {s1_span} seed(s), "
            f"fewer than required Stage 1 screen size ({s1_min_pairs})"
        )
    min_pairs = int(cfg["min_pairs_per_target_faction"])
    max_cap = int(cfg["max_pairs_cap"])
    alpha = float(cfg["alpha"])
    mwe = float(cfg["min_worthwhile_effect_pp"])
    min_vp = float(cfg["min_vp_share_delta_pp"])

    manifest_arms = {a["arm_id"]: a for a in build_arm_params(manifest)}
    seen: set[str] = set()
    parsed_rows: list[tuple[dict[str, Any], str, int, int, int, float, bool, bool, tuple[int, int]]] = []

    for row in finalists:
        arm_id, pairs, gained, lost, vp_delta = _validate_arm_row(row, manifest_arms, seen)
        if pairs > max_cap:
            raise ValueError(f"Arm {arm_id!r}: pairs ({pairs}) exceeds predeclared cap ({max_cap})")
        guards_ok = _require_bool(row, "guards_passed", arm_id)
        held_out_improved = _require_bool(row, "held_out_checkpoint_improved", arm_id)
        confirm_bounds = _parse_seed_range(row.get("seed_range"), f"Arm {arm_id!r}.seed_range")
        seed_span = confirm_bounds[1] - confirm_bounds[0] + 1
        if seed_span != pairs:
            raise ValueError(
                f"Arm {arm_id!r}: seed_range {list(confirm_bounds)} covers {seed_span} seed(s), "
                f"which does not match pairs ({pairs})"
            )
        if not (confirm_bounds[1] < s1_bounds[0] or confirm_bounds[0] > s1_bounds[1]):
            raise ValueError(
                f"Arm {arm_id!r}: confirmation seed_range {list(confirm_bounds)} overlaps "
                f"Stage 1 seed_range {list(s1_bounds)}"
            )
        parsed_rows.append((row, arm_id, pairs, gained, lost, vp_delta, guards_ok, held_out_improved, confirm_bounds))

    expected_ids = set(stage1_finalist_ids)
    if len(expected_ids) != len(stage1_finalist_ids):
        raise ValueError("stage1_finalist_ids contains duplicate arm IDs")
    unknown_ids = expected_ids - set(manifest_arms)
    if unknown_ids:
        raise ValueError(f"stage1_finalist_ids contains undeclared arm(s): {sorted(unknown_ids)}")
    if seen != expected_ids:
        missing = sorted(expected_ids - seen)
        extra = sorted(seen - expected_ids)
        raise ValueError(
            f"Stage 2 finalists must match frozen Stage 1 family: missing={missing}, extra={extra}"
        )

    m = len(parsed_rows)
    raw_p = [mcnemar_two_sided_p(gained, lost) for (_, _, _, gained, lost, _, _, _, _) in parsed_rows]
    holm_p = holm_bonferroni_adjust(raw_p)
    # Simultaneous family-wise Bonferroni alpha/m for order-invariant lower bounds against MWE.
    family_alpha = alpha / m

    rows: list[dict[str, Any]] = []
    any_expand_worthy = False
    for idx, (row, arm_id, pairs, gained, lost, vp_delta, guards_ok, held_out_improved, confirm_bounds) in enumerate(parsed_rows):
        wr_delta_pp = (gained - lost) / pairs * 100.0 if pairs > 0 else 0.0
        p_raw = raw_p[idx]
        p_adj = holm_p[idx]
        ci_lower_pp = paired_diff_lower_bound_pp(pairs, gained, lost, family_alpha)

        if pairs < min_pairs:
            verdict = "INCOMPLETE"
        elif not guards_ok or vp_delta < min_vp:
            verdict = "REJECT_REGRESSION"
        elif ci_lower_pp >= mwe and p_adj < alpha:
            verdict = "PROMOTE"
            if held_out_improved:
                any_expand_worthy = True
        elif pairs >= max_cap:
            verdict = "INCONCLUSIVE"
        else:
            verdict = "REJECT_INSUFFICIENT_EFFECT"

        rows.append(
            {
                "arm_id": arm_id,
                "faction": row["faction"],
                "gene": row["gene"],
                "pairs": pairs,
                "gained": gained,
                "lost": lost,
                "seed_range": list(confirm_bounds),
                "wr_delta_pp": wr_delta_pp,
                "holm_ci_lower_pp": ci_lower_pp,
                "vp_share_delta_pp": vp_delta,
                "mcnemar_p": p_raw,
                "holm_p": p_adj,
                "guards_passed": guards_ok,
                "held_out_checkpoint_improved": held_out_improved,
                "verdict": verdict,
            }
        )

    return {
        "family_size": m,
        "alpha": alpha,
        "min_worthwhile_effect_pp": mwe,
        "expand_pool": any_expand_worthy,
        "finalists": rows,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="cmd", required=True)

    p_emit = sub.add_parser("emit-arms", help="Validate manifest and write one-change-per-arm AiParams JSONs")
    p_emit.add_argument("--manifest", type=Path, default=DEFAULT_MANIFEST)
    p_emit.add_argument("--out-dir", type=Path, required=True)

    p_eval = sub.add_parser("evaluate", help="Evaluate Stage 1 or Stage 2 JSON results")
    p_eval.add_argument("--manifest", type=Path, default=DEFAULT_MANIFEST)
    p_eval.add_argument("--stage", choices=("1", "2"), required=True)
    p_eval.add_argument("--input", type=Path, required=True)

    args = parser.parse_args(argv)
    manifest = load_manifest(args.manifest)

    if args.cmd == "emit-arms":
        args.out_dir.mkdir(parents=True, exist_ok=True)
        arms = build_arm_params(manifest)
        for arm in arms:
            out_path = args.out_dir / f"{arm['arm_id']}.json"
            out_path.write_text(json.dumps(arm["ai_params"], indent=2) + "\n", encoding="utf-8")
        print(f"Wrote {len(arms)} arm parameter file(s) to {args.out_dir}")
        return 0

    payload = json.loads(args.input.read_text(encoding="utf-8"))
    if args.stage == "1":
        out = evaluate_stage1(manifest, payload)
    else:
        if not isinstance(payload, dict):
            raise ValueError(
                "Stage 2 input must be an object with 'stage1_finalist_ids', 'stage1_seed_range', and 'finalists'"
            )
        for req_key in ("stage1_finalist_ids", "stage1_seed_range", "finalists"):
            if req_key not in payload:
                raise ValueError(f"Stage 2 input missing required field {req_key!r}")
        out = evaluate_stage2(
            manifest,
            payload["finalists"],
            stage1_finalist_ids=payload["stage1_finalist_ids"],
            stage1_seed_range=payload["stage1_seed_range"],
        )
    print(json.dumps(out, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
