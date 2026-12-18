#!/usr/bin/env python3
"""Contested-air report (#2195): does a Bomber push still decide games against Fighters on guard?

Reads `hill_suite` outputs (one JSONL per fixture, every arm in the same file, as written by
`--arms control,guard --air-guard guard`) and prints, per fixture and pooled, for the control arm
and each guard arm: bomber-seat win rate (exact McNemar on the paired outcome), strikes ordered,
landed and intercepted, Bombers lost, cities the seat captured after Air Power, and the other
seats' Fighters and Oil.

    python3 tools/sim/air_contest_report.py --dir OUT_DIR [--control control] [--title TEXT]

`OUT_DIR` holds `<fixture-id>.jsonl` files.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))
import human_bench as hb  # noqa: E402


def load(path: Path) -> dict[str, dict[int, dict[str, Any]]]:
    """arm -> salt -> row."""
    arms: dict[str, dict[int, dict[str, Any]]] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            r = json.loads(line)
            arms.setdefault(r["arm"], {})[int(r["salt"])] = r
    return arms


def agg(rows: list[dict[str, Any]]) -> dict[str, float]:
    n = max(len(rows), 1)
    c = [r.get("air_contest") or {} for r in rows]

    def total(key: str) -> float:
        return float(sum(x.get(key) or 0 for x in c))

    ordered = total("seat_strikes_ordered")
    landed = float(sum(r["air"][0] for r in rows))
    intercepted = float(sum(r["air"][1] for r in rows))
    air_turns = max(total("air_turns"), 1.0)
    # Air Power timing: the seat's turn, and each other seat's lag behind it (run by run).
    seat_ap = [x["seat_air_power_turn"] for x in c if x.get("seat_air_power_turn")]
    lags: list[int] = []
    never = 0
    others = 0
    for r, x in zip(rows, c):
        got = x.get("ai_air_power_turn") or {}
        # The other seats that count: those holding a city at the end, or that learned it.
        # (The recorded games' human seat is seat 0; `cities` is indexed by seat.)
        alive = {str(i) for i, n in enumerate(r.get("cities", [])) if i > 0 and n > 0}
        others += len(alive | set(got))
        never += len(alive - set(got))
        if x.get("seat_air_power_turn"):
            lags.extend(int(t) - int(x["seat_air_power_turn"]) for t in got.values())
    lags.sort()
    player_turns = max(total("ai_player_turns"), 1.0)
    return {
        "n": float(len(rows)),
        "wins": float(sum(1 for r in rows if r.get("seat_won"))),
        "wr": 100.0 * sum(1 for r in rows if r.get("seat_won")) / n,
        "ordered": ordered / n,
        "landed": landed / n,
        "intercepted": intercepted / n,
        "intercept_pct": 100.0 * intercepted / max(landed + intercepted, 1.0),
        "bombers_peak": total("seat_bombers_max") / n,
        "bombers_lost": total("seat_bombers_lost") / n,
        "bombers_shot_down": (total("seat_bombers_lost") - total("seat_bombers_lost_with_city")) / n,
        "duel_taken": total("seat_duel_damage_taken") / max(intercepted, 1.0),
        "duel_dealt": total("seat_duel_damage_dealt") / max(intercepted, 1.0),
        "captures": total("seat_captures_after_air_power") / n,
        "seat_cities": sum(r.get("seat_cities", 0) for r in rows) / n,
        "fighters_avg": total("ai_fighter_turns") / air_turns,
        "fighters_max": total("ai_fighters_max") / n,
        "fighters_lost": total("ai_fighters_lost") / n,
        "oil_supplied": total("ai_oil_supplied") / player_turns,
        "oil_spare": total("ai_oil_spare") / player_turns,
        "seat_air_power": sum(seat_ap) / max(len(seat_ap), 1),
        "air_power_lag": float(lags[len(lags) // 2]) if lags else float("nan"),
        "air_power_never_pct": 100.0 * never / max(others, 1),
    }


def paired(base: dict[int, dict[str, Any]], cand: dict[int, dict[str, Any]]) -> dict[str, Any]:
    if set(base) != set(cand):
        raise ValueError("salt sets differ between arms")
    b_only = sum(1 for s in base if base[s]["seat_won"] and not cand[s]["seat_won"])
    c_only = sum(1 for s in base if not base[s]["seat_won"] and cand[s]["seat_won"])
    return {"base_only": b_only, "cand_only": c_only, "p": hb.mcnemar_two_sided_p(c_only, b_only)}


def summarize(files: list[Path], control: str) -> dict[str, Any]:
    games: list[dict[str, Any]] = []
    pooled_rows: dict[str, list[dict[str, Any]]] = {}
    pooled_pairs: dict[str, list[int]] = {}
    for f in sorted(files):
        arms = load(f)
        if control not in arms:
            raise ValueError(f"{f}: no {control!r} arm")
        entry: dict[str, Any] = {"id": f.stem, "arms": {}}
        for name, rows in arms.items():
            a = agg(list(rows.values()))
            if name != control:
                a.update(paired(arms[control], rows))
                tot = pooled_pairs.setdefault(name, [0, 0])
                tot[0] += a["base_only"]
                tot[1] += a["cand_only"]
            entry["arms"][name] = a
            pooled_rows.setdefault(name, []).extend(rows.values())
        games.append(entry)
    pooled: dict[str, Any] = {}
    for name, rows in pooled_rows.items():
        a = agg(rows)
        if name != control:
            b_only, c_only = pooled_pairs[name]
            a.update({"base_only": b_only, "cand_only": c_only, "p": hb.mcnemar_two_sided_p(c_only, b_only)})
        pooled[name] = a
    return {"control": control, "games": games, "pooled": pooled}


HEAD = (
    "| Fixture | Arm | Seat wins | McNemar p | Strikes ordered | Landed | Intercepted | "
    "Seat Bombers (peak) | Bombers lost (shot down) | Cities taken after Air Power | "
    "Defender Fighters (avg / peak) | Defender Oil (supplied / spare) |"
)
RULE = "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"


def row(label: str, arm: str, a: dict[str, Any]) -> str:
    p = f"{a['p']:.4f} (+{a['cand_only']}/-{a['base_only']})" if "p" in a else ""
    return (
        f"| {label} | {arm} | {int(a['wins'])}/{int(a['n'])} ({a['wr']:.1f}%) | {p} | "
        f"{a['ordered']:.1f} | {a['landed']:.1f} | {a['intercepted']:.1f} ({a['intercept_pct']:.1f}%) | "
        f"{a['bombers_peak']:.1f} | {a['bombers_lost']:.1f} ({a['bombers_shot_down']:.1f}) | "
        f"{a['captures']:.2f} | {a['fighters_avg']:.1f} / {a['fighters_max']:.1f} | "
        f"{a['oil_supplied']:.1f} / {a['oil_spare']:.1f} |"
    )


def render(summary: dict[str, Any], title: str) -> str:
    control = summary["control"]
    lines = [f"### {title}", "", HEAD, RULE]

    def ordered_arms(arms: dict[str, Any]) -> list[str]:
        return [control] + sorted(a for a in arms if a != control)

    for g in summary["games"]:
        for name in ordered_arms(g["arms"]):
            lines.append(row(f"`{g['id']}`", name, g["arms"][name]))
    for name in ordered_arms(summary["pooled"]):
        lines.append(row("**Pooled**", name, summary["pooled"][name]))
    lines += [
        "",
        "| Fixture | Arm | Seat knows Air Power (turn) | Other seats' median lag (turns) | Other seats that never learn it |",
        "|---|---|---:|---:|---:|",
    ]
    for g in summary["games"]:
        for name in ordered_arms(g["arms"]):
            a = g["arms"][name]
            lines.append(
                f"| `{g['id']}` | {name} | {a['seat_air_power']:.0f} | {a['air_power_lag']:+.0f} | "
                f"{a['air_power_never_pct']:.0f}% |"
            )
    lines.append("")
    for name in ordered_arms(summary["pooled"]):
        a = summary["pooled"][name]
        lines.append(
            f"- `{name}`: an intercepted strike cost the seat's aircraft {a['duel_taken']:.0f} health and the "
            f"interceptor {a['duel_dealt']:.0f}, on average; defenders lost {a['fighters_lost']:.2f} Fighters a run; "
            f"the seat ended with {a['seat_cities']:.1f} cities."
        )
    return "\n".join(lines) + "\n"


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--dir", type=Path, required=True)
    p.add_argument("--control", default="control")
    p.add_argument("--title", default="Contested-air test")
    p.add_argument("--json", type=Path, default=None)
    args = p.parse_args()
    summary = summarize(list(args.dir.glob("*.jsonl")), args.control)
    if args.json:
        args.json.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(render(summary, args.title))


if __name__ == "__main__":
    main()
