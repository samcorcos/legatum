# 2026-12-20 — Air counterplay, rules 164: what the fixtures show

Branch `claude/air-counterplay` (issue 2292). Decision: `docs/design/decisions/2026-12/20-air-counterplay-and-bomber-veterans.md`.

## What changed

- Bomber strike lowered so a level-3 Bomber no longer kills a full-health level-1 infantry unit of its own era in one strike; a level-4 one does, and two new Bombers kill a new infantry unit in one turn. City damage from a new Bomber is unchanged (the city bonus rose by the same amount).
- A Fighter guards as far as it strikes (Biplane 3, Fighter 5, Jet 6, Stealth 7; were 2/4/4/5).
- Normal AI empires run the Fighter guard (build, rebase, hold, upgrade) that only Hard ran. Easy does not.

## Measurement

Six recorded human Bomber rushes (`tools/sim/fixtures/human-games/air-<faction>-build.json`), replayed with `hill_suite --mode hybrid --end 350 --salts 32`: 192 games per row, the same 192 in every row. The seat is the recorded human's orders with a Hard brain for units the recording does not cover. `--rival-difficulty` (new in this branch) sets the rivals' level. Run locally, not on Actions.

| Rivals | Rules | Seat wins | Strikes landed / game | Intercepted / game | Seat Bombers lost | Rival Fighters (peak) |
| --- | --- | --- | --- | --- | --- | --- |
| Hard | 163 | 12 | 60.7 | 8.7 | 5.2 | 13.4 |
| Hard | 164 | 4 | 53.6 | 8.7 | 5.4 | 13.6 |
| Normal, no guard | 163 | 39 | 148.6 | 7.5 | 2.0 | 7.5 |
| Normal, no guard | 164 | 37 | 128.8 | 7.5 | 2.2 | 7.2 |
| Normal, guard | 164 | 33 | 98.6 | 9.9 | 3.2 | 14.3 |

Paired exact McNemar on seat wins: Hard 163 vs 164, 11 against 3, p = 0.057. Normal 163 vs 164 (no guard), p = 0.77. Normal guard off vs on (rules 164), 11 against 7, p = 0.48. Hard vs Normal, p < 0.001 in every pairing.

## What it means

1. **Against Hard the weaker strike is the part that shows.** Strikes landed fall 12% and wins fall from 12 to 4 (not significant on this sample). Interceptions per game did not move (8.7 both), so the wider guard radius is not shown to matter here: Hard already rebased its Fighters to the front.
2. **The Normal guard works but does not decide games.** Rival Fighters double and strikes landed fall 23%; wins move from 37 to 33, which is noise. One position (Mongols) is won 26 to 28 of 32 with or without the guard.
3. **Normal's real gap is research, not the guard.** In all 192 games every Normal rival reached Air Power after the seat: median 25 turns later, 55 turns for the worst tenth. Hard's median is 5 turns (and in 32 of 192 games a Hard rival got there first or on the same turn). No Fighter can exist before Air Power, so for those 25 turns a Normal empire has only Biplanes. A guard setting cannot close that.
4. **Hard's own Bomber offence** on old against new rules: see the table below.

Hard playing the seat itself from just before Flight (`air-<faction>-preflight.json`, `--mode hard`, Hard rivals, 192 paired games):

| Rules | Seat wins | Bombers built | Strikes ordered / game | Landed / game | Intercepted / game | Bombers lost | Captures after Air Power |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 163 | 57 | 3.2 | 35.7 | 27.3 | 8.4 | 2.3 | 5.09 |
| 164 | 56 | 3.3 | 27.9 | 19.4 | 8.5 | 2.7 | 5.43 |

McNemar 26 against 25, p = 1.0: the rules change does not move Hard's results. Hard builds about 3 Bombers a game and lands 20 to 27 strikes, against 54 to 61 for the recorded human rush, so Hard barely uses the air war on either rule set; its wins come from the ground. Strikes ordered fall 22% on rules 164, most likely because fewer strikes pass Hard's own worth-it checks at the lower strength (not traced).

## Human gate and censuses

- `tools/sim/human_bench.py`, `37bc0ece1` against `9d91b9959` (rules 163): Gate PASS. The gate covers turns 1 to 100, before aircraft exist, so it says nothing about the air war.
- Six-player censuses on `37bc0ece1`, 1,600 pairs each, 0 panics (PR 2312 comments; before #2330). Hard: best/worst 1.91x to 1.74x, one move at p < 0.05 (Aztecs +3.7 pp, p = 0.009; uncorrected, 13 tests). Normal (rules and guard together): best/worst without Rome 1.91x to 2.12x, Switzerland -4.8 pp (p = 0.006); Rome won 5 of 704 on the baseline.
- On `60a06c3a2`, which includes #2330: 800 pairs each, seeds 93001..93800, 0 panics. Easy is identical in every game (run 50911300751). Hard has no significant move, best/worst 1.81x to 2.01x (Sparta 21.6%, Mongols 10.7%; largest move Sparta +3.4 pp, p = 0.14; run 50911305031). Both ratios are above pillar 8's 1.5x bound.

## Not measured

- The Normal guard apart from the rules change in AI-against-AI games, and any Normal census that includes #2330.
- Browser (Playwright) tests.
- Any game where a human plays against the guard, or defends with Fighters against a Hard Bomber rush.
- The fixtures were recorded on rules 163 and replayed on 164 by re-versioning; the recorded orders were never chosen with the weaker Bomber in mind.

## Gotchas

- A unit test that assumed "health = 2 × one strike" is an exact two-strike kill broke: a wounded unit is weaker, so the second strike does more. Find the exact health by search instead.
- `rehash_scenarios` panics on files that are not scenarios: skip `scenarios/war/scripts/*.orders.json` and `tools/sim/fixtures/human-games/manifest.json`.
- The Stealth Technology tech-card line is parsed by the app (`techCardUnlocks`); keep its "strike up to N tiles away; guard N tiles" shape.
