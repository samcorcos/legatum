#!/usr/bin/env python3
"""Late-game air-combat benchmark runner & paired reporter (#1917).

Runs `hill_suite` over the `category: "air"` fixtures in `tools/sim/fixtures/human-games/manifest.json`
with strict seat isolation:
  - defense: frozen `hybrid` bomber seat (`--mode hybrid --seat-arm off`); other seats vary.
  - offense: candidate in bomber seat ONLY (`--mode hard --seat-arm only`); other seats stay shipped Normal.
  - all:     candidate in every AI seat (`--mode hard --seat-arm on`); integration check.
  - control: negative/taper-off controls (`--mode hybrid --seat-arm off`).
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent.parent
sys.path.insert(0, str(SCRIPT_DIR))
import human_bench as hb  # noqa: E402
import human_replay as hr  # noqa: E402


def select_games(
    manifest: Path,
    *,
    role: str,
    split: str,
    primary_only: bool,
    ids: list[str] | None = None,
) -> list[dict[str, Any]]:
    games = hr.load_games(manifest, split=None if split == "all" else split, ids=ids, category="air")
    if role == "control":
        return [g for g in games if g.get("stage") == "control"]
    non_ctrl = [g for g in games if g.get("stage") != "control"]
    if primary_only:
        target = "offense" if role == "offense" else "defense"
        return [g for g in non_ctrl if g.get("primary_for") == target]
    return non_ctrl


def validate_isolation(role: str, base_bin: Path, cand_bin: Path | None) -> None:
    """Isolated seat comparisons (`defense`, `offense`, `control`) must use one binary with
    parameter overrides so frozen seats (`hybrid` pilot or shipped opponents) cannot silently
    drift across binaries. Separate binaries are allowed only in `all` integration mode."""
    if role != "all" and cand_bin is not None and cand_bin.resolve() != base_bin.resolve():
        raise ValueError(
            f"role {role!r} requires a single binary with --base-params/--cand-params "
            f"(got distinct --cand-bin {cand_bin}); use --role all for two-binary integration checks"
        )
def role_flags(role: str) -> list[str]:
    if role in ("defense", "control"):
        return ["--mode", "hybrid", "--seat-arm", "off"]
    if role == "offense":
        return ["--mode", "hard", "--seat-arm", "only"]
    if role == "all":
        return ["--mode", "hard", "--seat-arm", "on"]
    raise ValueError(f"unknown role {role!r}")


def run_arm(
    replay_bin: Path,
    out_dir: Path,
    games: list[dict[str, Any]],
    *,
    role: str,
    label: str,
    salts: int,
    salt_start: int = 0,
    params: Path | None = None,
    threads: int | None = None,
) -> Path:
    out_dir.mkdir(parents=True, exist_ok=True)
    arm = f"{label}={params}" if params else label
    extra = role_flags(role)
    for g in games:
        cmd = [
            str(replay_bin),
            "--game", str(g["file"]),
            "--arms", arm,
            "--salts", str(salts),
            "--salt-start", str(salt_start),
            "--end", str(max(int(g.get("end", 0)) + 80, 350)),
            "--out", str(out_dir / f"{g['id']}.jsonl"),
            *extra,
        ]
        if threads:
            cmd += ["--threads", str(threads)]
        subprocess.run(cmd, cwd=str(REPO_ROOT), check=True, stderr=subprocess.DEVNULL)
    return out_dir


def load_rows(path: Path) -> dict[int, dict[str, Any]]:
    rows: dict[int, dict[str, Any]] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        r = json.loads(line)
        rows[int(r["salt"])] = r
    return rows


def agg_arm(rows: dict[int, dict[str, Any]]) -> dict[str, float]:
    n = max(len(rows), 1)
    wins = sum(1 for r in rows.values() if r.get("seat_won"))
    seat_landed = sum(r.get("air", [0] * 6)[0] for r in rows.values())
    seat_inter = sum(r.get("air", [0] * 6)[1] for r in rows.values())
    ai_landed = sum(r.get("air", [0] * 6)[2] for r in rows.values())
    ai_inter = sum(r.get("air", [0] * 6)[3] for r in rows.values())
    sb = sum(r.get("air_detail", {}).get("seat_bombers_built", 0) for r in rows.values())
    sf = sum(r.get("air_detail", {}).get("seat_fighters_built", 0) for r in rows.values())
    ab = sum(r.get("air_detail", {}).get("ai_bombers_built", 0) for r in rows.values())
    af = sum(r.get("air_detail", {}).get("ai_fighters_built", 0) for r in rows.values())
    ad = sum(r.get("air_detail", {}).get("ai_air_defence_built", 0) for r in rows.values())
    return {
        "n": float(len(rows)),
        "wins": float(wins),
        "wr": 100.0 * wins / n,
        "seat_strikes": seat_landed / n,
        "seat_inter": seat_inter / n,
        "ai_strikes": ai_landed / n,
        "ai_inter": ai_inter / n,
        "seat_bombers": sb / n,
        "seat_fighters": sf / n,
        "ai_bombers": ab / n,
        "ai_fighters": af / n,
        "ai_airdef": ad / n,
    }


def summarize_paired(
    base_dir: Path,
    cand_dir: Path | None,
    games: list[dict[str, Any]],
    *,
    role: str,
) -> dict[str, Any]:
    per_game = []
    tot_b_only = 0
    tot_c_only = 0
    tot_base_wins = 0
    tot_cand_wins = 0
    tot_n = 0
    for g in games:
        base_rows = load_rows(base_dir / f"{g['id']}.jsonl")
        b_stats = agg_arm(base_rows)
        entry: dict[str, Any] = {
            "id": g["id"],
            "source": g.get("source", g["id"]),
            "stage": g.get("stage", ""),
            "primary_for": g.get("primary_for"),
            "split": g["split"],
            "base": b_stats,
        }
        tot_base_wins += int(b_stats["wins"])
        tot_n += int(b_stats["n"])
        if cand_dir is not None:
            cand_rows = load_rows(cand_dir / f"{g['id']}.jsonl")
            if set(base_rows) != set(cand_rows):
                raise ValueError(f"{g['id']}: salt sets differ between baseline and candidate")
            c_stats = agg_arm(cand_rows)
            b_only = sum(1 for s in base_rows if base_rows[s]["seat_won"] and not cand_rows[s]["seat_won"])
            c_only = sum(1 for s in base_rows if not base_rows[s]["seat_won"] and cand_rows[s]["seat_won"])
            tot_b_only += b_only
            tot_c_only += c_only
            tot_cand_wins += int(c_stats["wins"])
            entry["cand"] = c_stats
            entry["delta_pp"] = c_stats["wr"] - b_stats["wr"]
            entry["base_only"] = b_only
            entry["cand_only"] = c_only
            entry["mcnemar_p"] = hb.mcnemar_two_sided_p(c_only, b_only)
        per_game.append(entry)

    out: dict[str, Any] = {
        "role": role,
        "games": per_game,
        "total_n": tot_n,
        "base_wr": 100.0 * tot_base_wins / max(tot_n, 1),
    }
    primary_target = "offense" if role == "offense" else "defense"
    is_primary_held_out = (
        role in ("defense", "offense")
        and len(per_game) > 0
        and all(e["split"] == "held_out" and e.get("primary_for") == primary_target for e in per_game)
    )
    out["scope"] = "primary_held_out" if is_primary_held_out else "descriptive"
    if cand_dir is not None:
        out["cand_wr"] = 100.0 * tot_cand_wins / max(tot_n, 1)
        out["delta_pp"] = out["cand_wr"] - out["base_wr"]
        out["base_only"] = tot_b_only
        out["cand_only"] = tot_c_only
        out["mcnemar_p"] = hb.mcnemar_two_sided_p(tot_c_only, tot_b_only)
        # Leave-one-out direction check by source game (Astra review), for directional roles only.
        by_src: dict[str, list[dict[str, Any]]] = {}
        for e in per_game:
            by_src.setdefault(e["source"], []).append(e)
        if role in ("defense", "offense") and len(by_src) >= 2:
            # Drop the single source game most favorable to candidate in this role.
            def src_favor(items: list[dict[str, Any]]) -> float:
                d = sum(x["delta_pp"] for x in items) / len(items)
                return -d if role == "defense" else d
            best_src = max(by_src, key=lambda k: src_favor(by_src[k]))
            rem = [e for e in per_game if e["source"] != best_src]
            rem_n = sum(int(e["base"]["n"]) for e in rem)
            rem_b = sum(int(e["base"]["wins"]) for e in rem)
            rem_c = sum(int(e["cand"]["wins"]) for e in rem)
            loo_delta = 100.0 * (rem_c - rem_b) / max(rem_n, 1)
            out["leave_one_out"] = {
                "dropped_source": best_src,
                "delta_pp": loo_delta,
                "direction_holds": (loo_delta < 0) if role == "defense" else (loo_delta > 0),
            }
    return out


def render_markdown(summary: dict[str, Any]) -> str:
    paired = "cand_wr" in summary
    scope_tag = "Primary Held-Out Gate" if summary.get("scope") == "primary_held_out" else "Descriptive / Diagnostic"
    lines = [f"### Air Benchmark ({summary['role']} — {scope_tag})"]
    if paired:
        lines.append(
            "| Game | Split | Base WR | Cand WR | Delta | McNemar p | Seat B (B→C) | AI F (B→C) | AI AD (B→C) | Seat Str/Int (B→C) |"
        )
        lines.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|")
        for g in summary["games"]:
            b, c = g["base"], g["cand"]
            lines.append(
                f"| `{g['id']}` | {g['split']} | {b['wr']:.1f}% | {c['wr']:.1f}% | {g['delta_pp']:+.1f} pp | "
                f"{g['mcnemar_p']:.4f} | {b['seat_bombers']:.1f}→{c['seat_bombers']:.1f} | "
                f"{b['ai_fighters']:.1f}→{c['ai_fighters']:.1f} | {b['ai_airdef']:.1f}→{c['ai_airdef']:.1f} | "
                f"{b['seat_strikes']:.1f}/{b['seat_inter']:.1f}→{c['seat_strikes']:.1f}/{c['seat_inter']:.1f} |"
            )
        lines.append("")
        lines.append(
            f"**Pooled ({summary['total_n']} runs):** Base {summary['base_wr']:.1f}% → Cand {summary['cand_wr']:.1f}% "
            f"({summary['delta_pp']:+.1f} pp, flips +{summary['cand_only']}/-{summary['base_only']}, exact McNemar p={summary['mcnemar_p']:.5f})"
        )
        if "leave_one_out" in summary:
            loo = summary["leave_one_out"]
            lines.append(
                f"**Leave-one-out (dropping `{loo['dropped_source']}`):** {loo['delta_pp']:+.1f} pp "
                f"({'HOLDS' if loo['direction_holds'] else 'FAILS'})"
            )
    else:
        lines.append("| Game | Split | Stage | Seat WR | Seat B | AI B | AI F | AI AD | Seat Str | Seat Int | AI Str |")
        lines.append("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|")
        for g in summary["games"]:
            b = g["base"]
            lines.append(
                f"| `{g['id']}` | {g['split']} | {g['stage']} | {b['wr']:.1f}% | {b['seat_bombers']:.1f} | "
                f"{b['ai_bombers']:.1f} | {b['ai_fighters']:.1f} | {b['ai_airdef']:.1f} | "
                f"{b['seat_strikes']:.1f} | {b['seat_inter']:.1f} | {b['ai_strikes']:.1f} |"
            )
        lines.append("")
        lines.append(f"**Pooled ({summary['total_n']} runs):** Seat WR {summary['base_wr']:.1f}%")
    return "\n".join(lines) + "\n"


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--manifest", type=Path, default=hr.DEFAULT_GAMES)
    p.add_argument("--role", choices=("defense", "offense", "all", "control"), required=True)
    p.add_argument("--split", choices=("train", "held_out", "all"), default="train")
    p.add_argument("--primary-only", action="store_true")
    p.add_argument("--salts", type=int, default=32)
    p.add_argument("--salt-start", type=int, default=0)
    p.add_argument("--threads", type=int, default=None)
    p.add_argument("--base-bin", type=Path, required=True)
    p.add_argument("--cand-bin", type=Path, default=None)
    p.add_argument("--base-params", type=Path, default=None)
    p.add_argument("--cand-params", type=Path, default=None)
    p.add_argument("--out", type=Path, required=True)
    args = p.parse_args()
    validate_isolation(args.role, args.base_bin, args.cand_bin)

    games = select_games(args.manifest, role=args.role, split=args.split, primary_only=args.primary_only)
    base_dir = run_arm(
        args.base_bin, args.out / "base", games,
        role=args.role, label="base", salts=args.salts, salt_start=args.salt_start,
        params=args.base_params, threads=args.threads,
    )
    cand_dir = None
    if args.cand_bin is not None or args.cand_params is not None:
        cand_dir = run_arm(
            args.cand_bin or args.base_bin, args.out / "cand", games,
            role=args.role, label="cand", salts=args.salts, salt_start=args.salt_start,
            params=args.cand_params, threads=args.threads,
        )
    summary = summarize_paired(base_dir, cand_dir, games, role=args.role)
    md = render_markdown(summary)
    (args.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    (args.out / "report.md").write_text(md, encoding="utf-8")
    print(md)


if __name__ == "__main__":
    main()
