#!/usr/bin/env python3
"""Curated behavioral gene-pool manifest validator, arm generator, and Holm-Bonferroni evaluator (#1102).

Pure stdlib. Generates schema-1 `AiParams` JSON files (one change per arm) from
`tools/sim/fixtures/gene-pool-pilot.json` and evaluates Stage 1 screening and
Stage 2 Holm-Bonferroni confirmation results against predeclared decision rules.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

from summarize_matrix import holm_bonferroni_adjust, mcnemar_two_sided_p

REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_MANIFEST = REPO_ROOT / "tools" / "sim" / "fixtures" / "gene-pool-pilot.json"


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


def evaluate_stage1(manifest: dict[str, Any], results: list[dict[str, Any]]) -> list[dict[str, Any]]:
    """Triage Stage 1 screening arms against the predeclared effect-size bar."""
    cfg = manifest["protocol"]["stage1_screen"]
    min_pairs = int(cfg["pairs_per_target_faction"])
    min_delta = float(cfg["min_wr_delta_pp"])
    evaluated: list[dict[str, Any]] = []
    for row in results:
        pairs = int(row["pairs"])
        gained = int(row["gained"])
        lost = int(row["lost"])
        wr_delta_pp = (gained - lost) / pairs * 100.0 if pairs > 0 else 0.0
        p_val = mcnemar_two_sided_p(gained, lost)
        if pairs < min_pairs:
            verdict = "INCOMPLETE"
        elif wr_delta_pp >= min_delta and float(row.get("vp_share_delta_pp", 0.0)) >= 0.0:
            verdict = "ADVANCE"
        else:
            verdict = "DROP"
        evaluated.append(
            {
                "arm_id": row["arm_id"],
                "faction": row["faction"],
                "gene": row["gene"],
                "pairs": pairs,
                "gained": gained,
                "lost": lost,
                "wr_delta_pp": wr_delta_pp,
                "vp_share_delta_pp": float(row.get("vp_share_delta_pp", 0.0)),
                "mcnemar_p": p_val,
                "verdict": verdict,
            }
        )
    return evaluated


def evaluate_stage2(manifest: dict[str, Any], finalists: list[dict[str, Any]]) -> dict[str, Any]:
    """Evaluate Stage 2 confirmation finalists with Holm-Bonferroni correction and regression guards."""
    cfg = manifest["protocol"]["stage2_confirm"]
    min_pairs = int(cfg["min_pairs_per_target_faction"])
    max_cap = int(cfg["max_pairs_cap"])
    alpha = float(cfg["alpha"])
    mwe = float(cfg["min_worthwhile_effect_pp"])
    min_vp = float(cfg["min_vp_share_delta_pp"])

    raw_p = [mcnemar_two_sided_p(int(r["gained"]), int(r["lost"])) for r in finalists]
    holm_p = holm_bonferroni_adjust(raw_p)

    rows: list[dict[str, Any]] = []
    any_expand_worthy = False
    for row, p_raw, p_adj in zip(finalists, raw_p, holm_p):
        pairs = int(row["pairs"])
        gained = int(row["gained"])
        lost = int(row["lost"])
        wr_delta_pp = (gained - lost) / pairs * 100.0 if pairs > 0 else 0.0
        vp_delta_pp = float(row.get("vp_share_delta_pp", 0.0))
        guards_ok = bool(row.get("guards_passed", True))
        held_out_improved = bool(row.get("held_out_checkpoint_improved", False))

        if pairs < min_pairs:
            verdict = "INCOMPLETE"
        elif not guards_ok or vp_delta_pp < min_vp:
            verdict = "REJECT_REGRESSION"
        elif wr_delta_pp >= mwe and p_adj < alpha:
            verdict = "PROMOTE"
            if held_out_improved:
                any_expand_worthy = True
        elif pairs >= max_cap:
            verdict = "INCONCLUSIVE"
        else:
            verdict = "REJECT_INSUFFICIENT_EFFECT"

        rows.append(
            {
                "arm_id": row["arm_id"],
                "faction": row["faction"],
                "gene": row["gene"],
                "pairs": pairs,
                "gained": gained,
                "lost": lost,
                "wr_delta_pp": wr_delta_pp,
                "vp_share_delta_pp": vp_delta_pp,
                "mcnemar_p": p_raw,
                "holm_p": p_adj,
                "guards_passed": guards_ok,
                "held_out_checkpoint_improved": held_out_improved,
                "verdict": verdict,
            }
        )

    return {
        "family_size": len(finalists),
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
        out = evaluate_stage2(manifest, payload)
    print(json.dumps(out, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
