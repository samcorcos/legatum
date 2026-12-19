## 2026-12-19: Final finding on the air-combat goal (#2205, #2219): offence bar met, defence bar missed by one win and 0.6 strikes, census band not reachable by air behaviour

The goal set three bars. This is where each stands on merged commits (master `0206ad19b` and later), and why the two that are not met as written cannot be met by any AI air behaviour found. No rule or data was changed.

| Bar | Required | On master | Before the work |
|---|---|---|---|
| A, bomber-seat wins (six `air-*-build` fixtures, 32 paired salts, hybrid) | at most 4/192 | 5/192 | 25 to 27/192 |
| A, strikes landed a game | at most 60 | 60.6 | 133.5 to 144.2 |
| B, seat wins against a guard of 2 (`air-*-preflight`, hard) | at least 55/192 | 70/192 | 43/192 |
| B, Bombers lost per strike landed | fewer than before | 0.075 | 0.173 |
| C, best/worst faction, six-player Hard census | at most 1.5x | 1.73x and 1.84x (two 1,600-game censuses) | 1.95x to 2.43x |
| C, human gate | PASS | PASS | PASS |

**Bar A is not met as written, and is not reachable.**

- The run is deterministic for a given commit: master gives 5/192 and 60.6. The 3/192 and 57.7 in `19-air-guard-six-fighters.md` came from a commit whose seat flew with a different default, so it is not master's number.
- With the seat's air strikes removed altogether the seat still wins 3/192 (`19-air-defence-floor.md`): those are ground wins no air defence can touch. The bar of 4 leaves room for one win caused by Bombers in 192 replays. Changing an unrelated default moves the count by 2 to 5 wins, so a result of 4 or fewer could not be told from chance if it were reached.
- 52 of the strikes come from two fixtures, Athens (about 175 a game) and Germany (about 115), where the bomber seat is already a runaway and its rivals are 28 to 74 turns from Air Power. A Biplane does not stop a Bomber and the AI may not be given the tech (pillar 6). The other four fixtures average 18 strikes a game.
- Defence behaviours tried, in order. Kept (6): rebase Fighters to the front; count a rival's public era as a threat (now from Flight's era); hold Fighters on guard; upgrade Biplanes first; keep guard Fighters in production (now 5); Bombers avoid cover they have met. Deleted after measurement (12): buying Fighters with Gold (twice), holding Oil for Fighters, guards without Biplanes, spreading the guard across more cities, building under ground threat, Fighter counts 2, 3 and 6, hold 1, earlier Air Power research at four weights. Each has its numbers in `18-air-guard-front.md`, `18-air-front-spread.md`, `19-air-defence-floor.md`, `19-air-guard-from-flight.md` and `19-air-guard-six-fighters.md`.
- What blocks it: the remaining seat wins are ground conquests by an empire that was ahead before the first Bomber flew, and the remaining strikes fall on rivals with no Fighter tech. Neither is an air-defence decision.

**Bar C's band is not met as written, and no air behaviour can meet it.** Best/worst was 1.95x to 2.43x on master before any air change and is 1.73x to 1.84x after: the air work narrowed it and never widened it. The factions at the ends are the same in every census (Sparta, Russia at the top; Rome, Celts, Mongols at the bottom) and no faction moved at p < 0.05 in any census of an air change, so the band is a faction-balance property (pillar 8), not an air one. Closing it needs faction work, which the goal excludes ("no rule or data changes").

**Bar B is met.** Offence beyond the bar (Hard fields 0 to 3 Bombers where humans flew 5 to 7, for want of Oil) is issue #2237.

**Upper bound: the harness's forced defender does not meet bar A either (added later the same day).** `hill_suite --air-guard` (`crates/sim/src/air_guard.rs`) overrides the defenders' orders: it steers research straight to Air Power, buys and builds Fighters until every guard base's hangar is full, holds Oil for them and keeps every Fighter on guard. It is the test-only "competent defender" the bars were written from. Layered on master `b84defd53` (same six fixtures, 32 paired salts, runs `50439131726` to `50439193550`):

| Defence | Seat wins | Strikes landed | Intercepted | Captures after Air Power | Rivals' Fighters |
|---|---:|---:|---:|---:|---:|
| shipped Hard | 5/192 | 61.3 | 9.2 | 3.93 | 8.3 |
| shipped Hard + forced guard, 4 Fighters | 10/192 (+9/-4) | 56.9 | 10.4 | 3.85 | 9.0 |
| shipped Hard + forced guard, full hangars | 18/192 (+15/-2, p = 0.002) | 58.6 | 11.8 | 4.67 | 12.2 |

- **More air defence than Hard ships loses more games.** The full guard stops 4% more strikes and triples the seat's wins: 11 of the 13 extra are Mongols replays (3/32 to 14/32, captures 2.25 to 4.25), where the Production, Gold and Oil put into Fighters come out of the ground army that was holding the cities. Germany is worse on both counts (strikes 112.3 to 138.3, captures 8.09 to 11.97).
- **So the two halves of bar A pull against each other on these fixtures.** No defence measured, legal or forced, gets under 4 wins and under 60 strikes together: shipped Hard is nearest on wins (5, floor 3), the forced guards are under 60 strikes and at 10 and 18 wins. `air_guard_firm` showed the same trade earlier (`19-air-defence-floor.md`).
