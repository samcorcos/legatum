#!/usr/bin/env python3
"""What the missions of a set of simulated games did, pooled over shard files.

    python3 tools/sim/mission_report.py NAME=GLOB [NAME=GLOB ...]

Each GLOB matches legatum-sim run files (`*-run.json`, or ai-bench.yml's `cand_*.json`). It reads
the counts each game recorded, so it works for any tree shape, and prints Markdown tables.
"""

from __future__ import annotations

import glob
import json
import statistics
import sys
from collections import Counter, defaultdict
from pathlib import Path

# Turns after the next Age began that an empire may still be busy with this one.
STUCK_AFTER = 25
TREES = Path(__file__).resolve().parents[2] / "crates/core/src/missions/trees"


def great_deeds() -> set[tuple[str, int, int]]:
    """(people, chapter, route) of each mission that asks for the people's great deed. A tree file
    lists its missions in order, two for each chapter."""
    found = set()
    for path in TREES.glob("*.rs"):
        missions = path.read_text(encoding="utf-8").split("deeds: &[")[1:]
        for i, mission in enumerate(missions):
            if "GreatDeed" in mission.split("]")[0]:
                found.add((path.stem.capitalize(), i // 2 + 1, i % 2 + 1))
    return found


def percentile(values: list[int], p: int) -> int:
    """Nearest rank, upper."""
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, len(ordered) * p // 100)]


def share(part: float, whole: float) -> str:
    return f"{100 * part / whole:.0f}%" if whole else "-"


class Arm:
    def __init__(self) -> None:
        self.turns: list[int] = []
        self.panics = 0
        self.unfinished = 0
        self.after_300 = 0
        self.victory: Counter = Counter()
        self.seats: Counter = Counter()
        self.wins: Counter = Counter()
        self.lead: dict[int, list[int]] = {100: [0, 0, 0], 150: [0, 0, 0]}
        # Chapter -> seats alive to see its Age, began one, did one, did both.
        self.chapter: dict[int, Counter] = defaultdict(Counter)
        self.slot: dict[tuple[str, int, int], Counter] = defaultdict(Counter)
        self.took: dict[int, list[int]] = defaultdict(list)
        self.done_turn: dict[int, list[int]] = defaultdict(list)
        self.stuck: Counter = Counter()
        # (people, chapter, route) -> turns it was done.
        self.done_at: dict[tuple[str, int, int], list[int]] = defaultdict(list)
        # Games in which anybody did each mission of the last chapter, and turns left after it.
        self.mission_games = 0
        self.finish_games: dict[int, set[int]] = defaultdict(set)
        self.finish_left: dict[int, list[int]] = defaultdict(list)
        self.wins_at: list[int] = []
        # Missions finished by each empire, and of each pair it saw: neither, one or both done.
        self.finished: dict[str, list[int]] = {"winner": [], "others": []}
        self.pairs: dict[str, Counter] = {"winner": Counter(), "others": Counter()}
        self.vp: dict[str, Counter] = {"winner": Counter(), "others": Counter()}
        self.vp_seats: Counter = Counter()

    def add(self, game: dict) -> None:
        if game.get("outcome") == "panic" or not game.get("players"):
            self.panics += 1
            return
        end = game["turns"]
        self.turns.append(end)
        winners = set(game.get("winner_players") or [])
        self.unfinished += not winners
        if winners:
            self.wins_at.append(end)
        self.after_300 += end > 300
        self.victory[game.get("victory_type") or "none"] += 1
        team_of = {p["id"]: p.get("team", p["id"]) for p in game["players"]}
        for p in game["players"]:
            self.seats[p["faction"]] += 1
            self.wins[p["faction"]] += p["id"] in winners
        telemetry = game.get("telemetry") or {}
        race = telemetry.get("vp_race") or {}
        for turn, count in self.lead.items():
            leaders = (race.get("leaders") or {}).get(str(turn))
            if not leaders or not winners:
                continue
            if len(leaders) > 1:
                count[2] += 1
                continue
            count[0] += 1
            count[1] += leaders[0] in {team_of[w] for w in winners}
        for seat, sources in ((telemetry.get("final_scores") or {}).get("players") or {}).items():
            side = "winner" if int(seat) in winners else "others"
            self.vp_seats[side] += 1
            self.vp[side].update(vp_by_kind(sources))
        missions = telemetry.get("missions")
        if missions:
            self.add_missions(missions, race, end, game)

    def add_missions(self, missions: dict, race: dict, end: int, game: dict) -> None:
        began = {int(e): c["revealed"] for e, c in (race.get("cards") or {}).items()}
        out = {e.get("player"): e.get("turn", end) for e in game.get("eliminations") or []}
        seats: dict[int, dict[int, list[dict]]] = defaultdict(lambda: defaultdict(list))
        for s in missions["slots"]:
            seats[s["seat"]][s["chapter"]].append(s)
        winners = set(game.get("winner_players") or [])
        last = max(s["chapter"] for s in missions["slots"])
        self.mission_games += 1
        for s in missions["slots"]:
            if s.get("completed") is None:
                continue
            self.done_at[(s["faction"], s["chapter"], s["route"])].append(s["completed"])
            if s["chapter"] == last:
                self.finish_games[s["route"]].add(self.mission_games)
                self.finish_left[s["route"]].append(end - s["completed"])
        for seat, chapters in seats.items():
            alive = out.get(seat, end)
            side = "winner" if seat in winners else "others"
            self.finished[side].append(
                sum(s.get("completed") is not None for slots in chapters.values() for s in slots)
            )
            for chapter, slots in chapters.items():
                opened = began.get(chapter + 1)
                if opened is None or opened > alive:
                    continue
                did = [s["completed"] for s in slots if s.get("completed") is not None]
                row = self.chapter[chapter]
                row["seats"] += 1
                row["begun"] += any(s.get("begun") for s in slots)
                row["one"] += bool(did)
                row["two"] += len(did) > 1
                row["count"] += len(did)
                self.pairs[side][min(len(did), 2)] += 1
                if did:
                    self.done_turn[chapter].append(min(did) - opened)
                for s in slots:
                    cell = self.slot[(s["faction"], chapter, s["route"])]
                    cell["seats"] += 1
                    cell["begun"] += bool(s.get("begun"))
                    cell["done"] += s.get("completed") is not None
                    if s.get("turns_taken") is not None:
                        self.took[chapter].append(s["turns_taken"])
            # The first Age it finished neither mission of, long after the next one began.
            for chapter in sorted(chapters):
                if any(s.get("completed") is not None for s in chapters[chapter]):
                    continue
                following = began.get(chapter + 2)
                if following is not None and following + STUCK_AFTER <= alive:
                    self.stuck[chapter] += 1
                break


def vp_by_kind(sources: dict) -> Counter:
    kinds: Counter = Counter()
    for name, vp in sources.items():
        if name != "total" and isinstance(vp, (int, float)):
            kinds[name] += vp
    return kinds


def report(name: str, arm: Arm) -> None:
    n = len(arm.turns)
    if not n:
        print(f"## {name}\n\nNo games.\n")
        return
    print(f"## {name}: {n} games\n")
    print("| | |\n| --- | --- |")
    print(f"| Last turn, median / 90th percentile | {percentile(arm.turns, 50)} / {percentile(arm.turns, 90)} |")
    print(f"| Longer than 300 turns | {arm.after_300} ({share(arm.after_300, n)}) |")
    print(f"| Ended without a winner / crashed | {arm.unfinished} / {arm.panics} |")
    print("| Ended by | " + ", ".join(f"{k} {v}" for k, v in arm.victory.most_common()) + " |")
    if arm.wins_at:
        marks = ", ".join(f"{p}% {percentile(arm.wins_at, p)}" for p in (10, 25, 50, 75, 90))
        print(f"| Turn of the win: first, then by share of games won, last "
              f"| {min(arm.wins_at)}; {marks}; {max(arm.wins_at)} |")
    for turn, (sole, won, tied) in arm.lead.items():
        print(f"| Sole VP leader at turn {turn} goes on to win | {share(won, sole)} of {sole} ({tied} tied) |")
    for side in ("winner", "others"):
        seats = arm.vp_seats[side]
        split = ", ".join(f"{k} {v / seats:.2f}" for k, v in arm.vp[side].most_common() if v) if seats else "-"
        print(f"| VP each, {side} | {split} |")
    for side in ("winner", "others"):
        if arm.finished[side]:
            pairs = arm.pairs[side]
            seen = sum(pairs.values())
            done = arm.finished[side]
            print(f"| Missions finished, {side} | {sum(done) / len(done):.1f} each; of the pairs they saw: "
                  f"both {share(pairs[2], seen)}, one {share(pairs[1], seen)}, neither {share(pairs[0], seen)} |")
    print("\n| People | Seats | Wins | Win rate |\n| --- | --- | --- | --- |")
    rates = {f: arm.wins[f] / s for f, s in arm.seats.items()}
    for f, rate in sorted(rates.items(), key=lambda x: -x[1]):
        print(f"| {f} | {arm.seats[f]} | {arm.wins[f]} | {100 * rate:.1f}% |")
    if min(rates.values()) > 0:
        print(f"\nBest over worst: {max(rates.values()) / min(rates.values()):.2f}\n")
    if not arm.chapter:
        return
    print("| Chapter (Age) | Empires that saw it | Began one | Did one | Did both | Missions each "
          "| First done, turns after the Age began | Turns taken | Stuck here |")
    print("| --- | --- | --- | --- | --- | --- | --- | --- | --- |")
    for c, row in sorted(arm.chapter.items()):
        seats = row["seats"]
        median = lambda values: f"{statistics.median(values):.0f}" if values else "-"
        print(f"| {c} ({c + 1}) | {seats} | {share(row['begun'], seats)} | {share(row['one'], seats)} "
              f"| {share(row['two'], seats)} | {row['count'] / seats:.2f} | {median(arm.done_turn[c])} "
              f"| {median(arm.took[c])} | {arm.stuck[c]} |")
    print(f"\nStuck: neither mission done {STUCK_AFTER} turns after the next Age began.\n")
    great = great_deeds()
    last = max(arm.chapter)
    for route in (1, 2):
        left = arm.finish_left[route]
        print(f"{last}-{route} done in {len(arm.finish_games[route])} of {arm.mission_games} games, "
              f"by {len(left)} empires"
              + (f", a median {statistics.median(left):.0f} turns before the end." if left else "."))
    print("\n| People | Chapter.route | Seen | Began | Done | Turn done, 10% / median / 90% |")
    print("| --- | --- | --- | --- | --- | --- |")
    for (f, c, r), cell in sorted(arm.slot.items()):
        if (f, c, r) in great:
            at = arm.done_at[(f, c, r)]
            when = " / ".join(str(percentile(at, p)) for p in (10, 50, 90)) if at else "-"
            print(f"| {f} | {c}.{r} | {cell['seats']} | {share(cell['begun'], cell['seats'])} "
                  f"| {share(cell['done'], cell['seats'])} | {when} |")
    print("\nThe missions with a people's great deed.\n")
    print("| People | Chapter.route | Seen | Began | Done |\n| --- | --- | --- | --- | --- |")
    for (f, c, r), cell in sorted(arm.slot.items()):
        if cell["done"] * 20 < cell["seats"]:
            print(f"| {f} | {c}.{r} | {cell['seats']} | {cell['begun']} | {cell['done']} |")
    print("\nOnly missions done by fewer than 1 in 20 of the empires that saw their Age.\n")


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    for spec in sys.argv[1:]:
        name, _, pattern = spec.partition("=")
        files = sorted(glob.glob(pattern))
        if not files:
            sys.exit(f"no files match {pattern}")
        arm = Arm()
        for path in files:
            with open(path, encoding="utf-8") as f:
                for game in json.load(f)["games"]:
                    arm.add(game)
        report(name, arm)


if __name__ == "__main__":
    main()
