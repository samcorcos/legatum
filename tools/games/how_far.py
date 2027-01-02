#!/usr/bin/env python3
"""How far people got in their games, by the date of the build they started on (docs/ops/loops/game-analysis.md).

  how_far.py [--weeks N] [--by day]     prints a table of shares; each says how many games it is a share of

It prints only counts it worked out itself: no text, id or time from an upload. The numbers it keeps between runs, one
small row a game, are in <home>/how-far.json on the machine that runs it. The results describe players, so they
go in the maintainer's private report and never on GitHub.
Run it from a clone with the whole history, where wrangler is signed in. Standard library only.
"""
from __future__ import annotations

import argparse
import datetime as dt
import json
import math
import os
import subprocess
import sys
import threading
import time
import urllib.error
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from tools.games import analyse_games as ag  # noqa: E402
from tools.games import daily_games as dg  # noqa: E402

TURNS = (10, 30, 50, 100)
MISSION_TURN = 60
MISSIONS_COMMIT = "c975271f87"  # missions became the standard game (#3891)
FINISHED = ("vp", "draw", "elimination", "turn-limit")
WAIT = dt.timedelta(days=2)  # time to get far; it depends only on the start, so it favours neither short nor long games
# One person's games resemble each other, and uploads don't say whose they are, so a difference must still show if every
# two games held only as much information as one.
GAMES_AS_ONE = 2
LEAST = 5 * GAMES_AS_ONE  # no comparison where either row would expect fewer games than this on either side of the share
READ_GAP = 0.35  # seconds between reads: Cloudflare allows 1,200 requests in five minutes, and other jobs share that


def numbers(record: dict) -> dict:
    """Everything kept from a record: whether it counts, its turns, and the turn a person first gave the order to
    begin a mission."""
    m, tape = record["metadata"], record["tape"]
    if m.get("mode") is not None:
        return {"skip": "training"}
    if record.get("initial_state") is not None or ag.whole(m.get("first_turn"), 10_000) != 1:
        return {"skip": "starts mid-game"}
    if m.get("parent_game_id") is not None:
        return {"skip": "copy"}
    turns = dg.rows(tape["turns"])
    if ag.whole(m.get("turn_count"), 10_000) != len(turns):
        return {"skip": "odd"}
    people = {ag.whole(s.get("player"), 64) for s in dg.rows(m["seats"]) if s.get("human") is True}
    away = {(ag.whole(t.get("turn"), 10_000), seat) for t in dg.rows(record.get("stand_ins")) for seat in dg.whole_list(t.get("seats"))}
    begun = [turn for t in turns if (turn := ag.whole(t.get("turn"), 10_000)) is not None
             for seat in people if seat is not None and (turn, seat) not in away
             for o in dg.rows((t.get("orders") or {}).get(str(seat)))
             if o.get("type") == "PursueMission" and ag.whole(o.get("city")) is not None]
    return {"turns": len(turns), "mission": min(begun, default=None)}


def start_of(game: dict) -> dt.datetime:
    return dt.datetime.fromtimestamp(int(dg.game_id(game["key"])[4:17]) / 1000, dt.timezone.utc)


def period(day: dt.date, by: str) -> dt.date:
    return day if by == "day" else day - dt.timedelta(days=day.weekday())


def read_all(games: list[dict], kept: dict, read, numbers=numbers) -> dict:
    """The numbers of every game, by key. Only uploads not seen before are fetched."""
    gate, slot = threading.Lock(), [0.0]

    def one(game: dict) -> dict | None:
        for attempt in range(4):
            with gate:
                wait = slot[0] - time.monotonic()
                slot[0] = max(slot[0], time.monotonic()) + READ_GAP
            time.sleep(max(0.0, wait))
            try:
                return {**numbers(ag.json_or_gzip(read(game["key"]))), "etag": game["etag"]}
            except urllib.error.HTTPError as e:
                e.close()
                if e.code not in (429, 500, 502, 503, 504):
                    return None
                time.sleep(20 * READ_GAP * (attempt + 1))
            except Exception:  # a stranger's file can fail in any way, and the error can quote it
                return None
        return None

    done = {g["key"]: kept[g["key"]] for g in games if kept.get(g["key"], {}).get("etag") == g["etag"]}
    todo = [g for g in games if g["key"] not in done]
    with ThreadPoolExecutor(max_workers=8) as pool:
        done.update((g["key"], n) for g, n in zip(todo, pool.map(one, todo)) if n)
    return done


def tally(games: list[dict]) -> dict:
    """Each column as (how many did, out of how many)."""
    n = len(games)
    late = [g for g in games if g["missions"] and g["turns"] >= MISSION_TURN]
    return {**{f"turn {t}": (sum(g["turns"] >= t for g in games), n) for t in TURNS},
            "finished": (sum(g["finished"] for g in games), n),
            f"mission by turn {MISSION_TURN}": (sum((g["mission"] or 10**6) <= MISSION_TURN for g in late), len(late))}


def change(now: tuple[int, int], before: tuple[int, int] | None) -> str:
    """Against the row before: up, down, = (could easily be chance), or nothing when there is too little to compare."""
    if not before or not now[1] or not before[1]:
        return ""
    share = (now[0] + before[0]) / (now[1] + before[1])
    if min(now[1], before[1]) * min(share, 1 - share) < LEAST:
        return ""
    error = math.sqrt(GAMES_AS_ONE * share * (1 - share) * (1 / now[1] + 1 / before[1]))
    gap = now[0] / now[1] - before[0] / before[1]
    return " =" if abs(gap) <= 2 * error else " up" if gap > 0 else " down"


def table(rows: dict[dt.date, list[dict]], by: str) -> str:
    counts = {day: tally(rows[day]) for day in sorted(rows)}
    heads = list(tally([]))
    lines = [f"| builds of {'' if by == 'day' else 'the week from '}| games | " + " | ".join(heads) + " |", "| --- |" + " --- |" * (len(heads) + 1)]
    before: dict = {}
    for day, row in counts.items():
        cells = [f"{100 * a / n:.0f}% of {n}{change((a, n), before.get(h))}" if n else "-" for h, (a, n) in row.items()]
        lines.append(f"| {day} | {len(rows[day])} | " + " | ".join(cells) + " |")
        before = row
    return "\n".join(lines)


def where_they_stop(games: list[dict]) -> str:
    """Of the games that got to each stage, how many stopped in it."""
    marks = (1, *TURNS)
    parts = []
    for a, b in zip(marks, marks[1:]):
        here = [g for g in games if g["turns"] >= a]
        left = sum(g["turns"] < b and not g["finished"] for g in here)
        if here:
            # The stretches differ in length, so the rate for every ten turns is what compares them.
            each_ten = 1 - (1 - left / len(here)) ** (10 / (b - a))
            parts.append(f"turns {a} to {b - 1}: {100 * left / len(here):.0f}% of {len(here)} ({100 * each_ten:.0f}% every ten turns)")
    return "Left without finishing, of the games that got that far: " + "; ".join(parts) + "."


def report(listing: list[dict], read, dates: dict[str, dt.date], with_missions: set[str], kept: dict,
           now: dt.datetime, weeks: int, by: str) -> tuple[str, dict]:
    first = period(now.date(), "week") - dt.timedelta(weeks=weeks - 1)
    recent = [g for g in listing if "*" in str(g.get("seats")) and dates.get(str(g.get("engine")), dt.date.min) >= first]
    settled = [g for g in recent if now - start_of(g) >= WAIT]
    played = [g for g in settled if dg.turns_of(g) >= 1]
    found = read_all(played, kept, read)
    rows: dict[dt.date, list[dict]] = {}
    skipped: dict[str, int] = {}
    for g in played:
        n = found.get(g["key"], {"skip": "unreadable"})
        if "skip" in n:
            skipped[n["skip"]] = skipped.get(n["skip"], 0) + 1
            continue
        rows.setdefault(period(dates[g["engine"]], by), []).append(
            {**n, "finished": g.get("outcome") in FINISHED, "missions": g["engine"] in with_missions})
    out = [table(rows, by), "", where_they_stop([g for games in rows.values() for g in games]) if rows else "No games.", "",
           f"Left out: {len(recent) - len(settled)} started less than {WAIT.days} days ago, {len(settled) - len(played)} where no turn ended"
           + "".join(f", {n} {why}" for why, n in sorted(skipped.items())) + ".",
           f"Compared with the row above: up or down is more than chance usually gives, = could easily be chance, "
           "no mark means there is no row above or too little to compare.",
           "These are games, not people: nothing says which games are one person's."]
    return "\n".join(out) + "\n", found


def git(*args: str) -> list[str]:
    return subprocess.run(["git", *args], cwd=ag.HERE, capture_output=True, text=True, check=True).stdout.splitlines()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--home", default=str(dg.HOME))
    ap.add_argument("--weeks", type=int, default=4, help="weeks of builds to show, this one included")
    ap.add_argument("--by", choices=("week", "day"), default="week")
    args = ap.parse_args()
    dates = {c: dt.datetime.fromtimestamp(int(t), dt.timezone.utc).date()
             for c, t in (line.split() for line in git("log", "--format=%H %ct", "origin/master"))}
    with_missions = set(git("rev-list", f"{MISSIONS_COMMIT}^..origin/master"))
    store = Path(args.home).expanduser() / "how-far.json"
    kept = json.loads(store.read_text()) if store.is_file() else {}
    read = dg.bucket()
    listing = dg.list_games(dt.datetime.min.replace(tzinfo=dt.timezone.utc), read)
    text, found = report(listing, read, dates, with_missions, kept, dt.datetime.now(dt.timezone.utc), args.weeks, args.by)
    store.parent.mkdir(parents=True, exist_ok=True)
    stored = {g["key"] for g in listing}
    fresh = store.with_suffix(f".{os.getpid()}.tmp")
    fresh.write_text(json.dumps({k: v for k, v in {**kept, **found}.items() if k in stored}))
    fresh.replace(store)
    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    os.umask(0o077)
    sys.exit(main())
