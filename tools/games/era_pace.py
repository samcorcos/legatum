#!/usr/bin/env python3
"""How long each era lasts in finished games against Normal AI, and how far technologies land from their real years.

  era_pace.py [--weeks N] [--since COMMIT]

The target is in docs/design/arc-of-history.md, "The pace of a game". An era's turn is the median turn its
technologies were learned, and its length is the gap to the next era's. The era label on screen is no use for this: it
waits for the last technology of an era, then can jump two eras at once.
A record does not say which technology was learned, only how many, so this follows each seat's research queue. What it
leaves out and how it can be wrong is in tools/games/README.md. It prints only numbers and our own names. Run it where
wrangler is signed in. Standard library only.
"""
from __future__ import annotations

import argparse
import datetime as dt
import functools
import json
import re
import sys
from pathlib import Path
from statistics import median

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from tools.games import analyse_games as ag  # noqa: E402
from tools.games import daily_games as dg  # noqa: E402
from tools.games import how_far as hf  # noqa: E402

CORE = Path(__file__).resolve().parents[2] / "crates" / "core" / "src"
ERAS = ("Ancient", "Classical", "Medieval", "Renaissance", "Industrial", "Machine Age", "Electronic Age", "Modern", "Future")
ENDED = ("vp", "elimination", "turn-limit")
LEAST_TURNS = 100
MOST_SEATS = 8
LEAST_TECHS = 4  # an era counts for a seat once it knows this many of its technologies
ERA_BAND = (25, 35)
TECH_BAND = 20
ENOUGH = 30  # finished games before a number is a reason to change a cost


def learned(record: dict, seat: int) -> dict[str, int]:
    """The turn a seat learned each technology. One that did not come from its queue is left out."""
    orders = {t.get("turn"): dg.rows((t.get("orders") or {}).get(str(seat))) for t in dg.rows(record["tape"]["turns"])}
    queue: list = []
    found: dict[str, int] = {}
    before = None
    for row in dg.rows(record["telemetry"]):
        known = next((ag.whole(p.get("techs"), 200) for p in dg.rows(row.get("players")) if p.get("player") == seat), None)
        turn = ag.whole(row.get("turn"), 10_000)
        if known is None or turn is None:
            continue
        gifts: list[str] = []
        for o in orders.get(turn, []):
            if o.get("type") == "SetResearchQueue" and isinstance(o.get("techs"), list):
                queue = o["techs"][:len(ag.META_TECHS)]
            elif o.get("type") == "SetResearch":
                queue = [o.get("tech")]
            elif isinstance(a := o.get("action"), dict) and a.get("action") == "ChooseFreeTechs" and isinstance(a.get("techs"), list):
                gifts += [t for t in a["techs"][:len(ag.META_TECHS)] if isinstance(t, str)]
        queue = [t for t in queue if t not in gifts]
        # Gifts arrive before research, and research finishes at most one technology a turn.
        if before is not None and known - before - len(gifts) > 0 and queue:
            tech = ag.pick(queue.pop(0), ag.META_TECHS)
            if tech:
                found.setdefault(tech, turn)
        before = known
    return found


def numbers(record: dict) -> dict:
    """Checks the listing's claims again in the record itself: anyone can upload one."""
    m, tape = record["metadata"], record["tape"]
    seats = {ag.whole(s.get("player"), MOST_SEATS - 1): s for s in dg.rows(m["seats"])}
    people = {p for p, s in seats.items() if s.get("human") is True}
    ai = set(seats) - people
    turns = ag.whole(m.get("turn_count"), 10_000)
    if (m.get("mode") is not None or record.get("initial_state") is not None or m.get("parent_game_id") is not None
            or ag.whole(m.get("first_turn"), 10_000) != 1 or m.get("outcome") not in ENDED
            or turns is None or turns < LEAST_TURNS or turns != len(dg.rows(tape["turns"]))
            or None in seats or len(seats) != len(m["seats"]) or not people or not ai
            or any(seats[p].get("difficulty") != "Hard" for p in ai)
            or any(s.get("search") for s in dg.rows(tape["setup"].get("players")))):
        return {"skip": True}
    # A seat an AI played for a while is not a person's pace.
    away = {seat for t in dg.rows(record.get("stand_ins")) for seat in dg.whole_list(t.get("seats"))}
    return {"people": [learned(record, p) for p in sorted(people - away)], "ai": [learned(record, p) for p in sorted(ai)]}


def era_turns(techs: dict[str, int]) -> dict[int, float]:
    by_era: dict[int, list[int]] = {}
    for tech, turn in techs.items():
        by_era.setdefault(ag.META_TECH_ERA[tech], []).append(turn)
    return {era: median(turns) for era, turns in by_era.items() if len(turns) >= LEAST_TECHS}


def real_years() -> dict[str, int]:
    return {t: int(y) for t, y in re.findall(r"\(TechId::(\w+), (-?\d+)\)", (CORE / "calendar.rs").read_text())}


@functools.cache
def calendar() -> list[tuple[int, int]]:
    return [(a["turn"], a["year"]) for a in json.loads((CORE / "calendar.json").read_text())["anchors"]]


def due_turn(year: int) -> float:
    """The turn the calendar shows this year."""
    anchors = calendar()
    if year <= anchors[0][1]:
        return anchors[0][0]
    for (a, start), (b, end) in zip(anchors, anchors[1:]):
        if year <= end:
            return a + (b - a) * (year - start) / (end - start)
    return anchors[-1][0]


def cell(values: list[float]) -> str:
    return f"{median(values):.0f} ({len(values)})" if values else "-"


def report(games: list[dict]) -> str:
    people, ai = ([s for g in games for s in g[k]] for k in ("people", "ai"))
    eras = {who: [era_turns(s) for s in seats] for who, seats in (("people", people), ("ai", ai))}
    lines = [f"{len(games)} finished games of {LEAST_TURNS} turns or more, every AI at Normal. Seats counted in brackets.", "",
             "| Era | Middle turn, people | Middle turn, AI | Target | Turns to the next era, people | AI |", "| --- | --- | --- | --- | --- | --- |"]
    for era, name in enumerate(ERAS):
        mids = {who: [m[era] for m in ms if era in m] for who, ms in eras.items()}
        gaps = {who: [m[era + 1] - m[era] for m in ms if era in m and era + 1 in m] for who, ms in eras.items()}
        off = gaps["people"] and not ERA_BAND[0] <= round(median(gaps["people"])) <= ERA_BAND[1]
        lines.append(f"| {name} | {cell(mids['people'])} | {cell(mids['ai'])} | {15 + 30 * era} | {cell(gaps['people'])}{' off' if off else ''} | {cell(gaps['ai'])} |")
    lines += ["", f"Technologies people learn more than {TECH_BAND} turns from their real year:"]
    for tech, year in real_years().items():
        turns = [s[tech] for s in people if tech in s]
        if turns and abs(gap := median(turns) - due_turn(year)) > TECH_BAND:
            lines.append(f"- {tech}: turn {median(turns):.0f}, due {due_turn(year):.0f} ({gap:+.0f}, {len(turns)} seats)")
    if len(games) < ENOUGH:
        lines += ["", f"Fewer than {ENOUGH} games: not enough to change a cost."]
    return "\n".join(lines) + "\n"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--weeks", type=int, default=4, help="games started in the last N weeks")
    ap.add_argument("--since", help="only games on an engine that holds this commit")
    args = ap.parse_args()
    builds = set(hf.git("rev-list", f"{args.since}^..origin/master")) if args.since else None
    first = dt.datetime.now(dt.timezone.utc) - dt.timedelta(weeks=args.weeks)
    read = dg.bucket()
    games = [g for g in dg.list_games(first, read) if g.get("outcome") in ENDED and dg.turns_of(g) >= LEAST_TURNS and hf.start_of(g) >= first
             and {"*" in s or s.endswith(":Hard") for s in str(g.get("seats")).split()} == {True}
             and (builds is None or g.get("engine") in builds)]
    found = hf.read_all(games, {}, read, numbers)
    sys.stdout.write(report([n for n in found.values() if "people" in n]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
