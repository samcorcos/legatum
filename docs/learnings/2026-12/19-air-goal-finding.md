## 2026-12-19: Final finding on the air-combat goal (#2205, #2219): offence bar met, defence bar missed by one win and 0.6 strikes, census band not reachable by air behaviour

The goal set three bars. This is where each stands on merged commits (master `0206ad19b` and later), and why the two that are not met as written cannot be met by any AI air behaviour found. No rule or data was changed.

| Bar | Required | On master | Before the work |
|---|---|---|---|
| A, bomber-seat wins (six `air-*-build` fixtures, 32 paired salts, hybrid) | at most 4/192 | 5/192 | 25 to 27/192 |
| A, strikes landed a game | at most 60 | 60.6 | 133.5 to 144.2 |
| B, seat wins against a guard of 2 (`air-*-preflight`, hard) | at least 55/192 | 70/192 | 43/192 |
| B, Bombers lost per strike landed | fewer than before | 0.075 | 0.173 |
| C, best/worst faction, six-player Hard census | at most 1.5x | 1.73x to 1.84x (three 1,600-game censuses) | 1.95x to 2.43x |
| C, human gate | PASS | PASS | PASS |

**Bar A is not met as written, and is not reachable.**

- The run is deterministic for a given commit: master gives 5/192 and 60.6. The 3/192 and 57.7 in `19-air-guard-six-fighters.md` came from a commit whose seat flew with a different default, so it is not master's number.
- With the seat's air strikes removed altogether the seat still wins 3/192 (`19-air-defence-floor.md`): those are ground wins no air defence can touch. The bar of 4 leaves room for one win caused by Bombers in 192 replays. Changing an unrelated default moves the count by 2 to 5 wins, so a result of 4 or fewer could not be told from chance if it were reached.
- 52 of the strikes come from two fixtures, Athens (about 175 a game) and Germany (about 115), where the bomber seat is already a runaway and its rivals are 28 to 74 turns from Air Power. A Biplane does not stop a Bomber and the AI may not be given the tech (pillar 6). The other four fixtures average 18 strikes a game.
- Defence behaviours tried, in order. Kept (6): rebase Fighters to the front; count a rival's public era as a threat (now from Flight's era); hold Fighters on guard; upgrade Biplanes first; keep guard Fighters in production (now 5); Bombers avoid cover they have met. Deleted after measurement (12): buying Fighters with Gold (twice), holding Oil for Fighters, guards without Biplanes, spreading the guard across more cities, building under ground threat, Fighter counts 2, 3 and 6, hold 1, earlier Air Power research at four weights. Each has its numbers in `18-air-guard-front.md`, `18-air-front-spread.md`, `19-air-defence-floor.md`, `19-air-guard-from-flight.md` and `19-air-guard-six-fighters.md`.
- What blocks it: the remaining seat wins are ground conquests by an empire that was ahead before the first Bomber flew, and the remaining strikes fall on rivals with no Fighter tech. Neither is an air-defence decision.

**Bar C's band is not met as written, and no air behaviour can meet it.** Best/worst was 1.95x to 2.43x on master before any air change and is 1.73x to 1.84x after: the air work narrowed it and never widened it. The factions at the ends are the same in every census (Sparta, Russia at the top; Rome, Celts, Mongols at the bottom) and no faction moved at p < 0.05 in any of the three air censuses, so the band is a faction-balance property (pillar 8), not an air one. Closing it needs faction work, which the goal excludes ("no rule or data changes").

**Bar B is met.** Offence beyond the bar (Hard fields 0 to 3 Bombers where humans flew 5 to 7, for want of Oil) is issue #2237.
