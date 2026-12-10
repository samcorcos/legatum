# Player campaigns, step 1 spike (#1431)

Question: can Hard's existing combat code, scoped to a group of the player's units and pinned on one city, take that city reliably enough to hand it to the player as a "campaign"? Bar fixed before the run (issue #1431): on battles where the attacker has at least 2x local strength, capture rate at least 90%, units lost no worse than the forced `storm`, no battle losing more than half the force without a capture, zero orders leaving the campaign area, and the starting forecast's capture turn within 2 turns of the outcome in at least 80% of battles.

Run: `cargo run --release -p legatum-sim --example combat_lab -- --campaign-compare DIR --repeats 8` (about 40 s on 4 cores), master `244e23c` plus this branch. Files: `campaign-compare.json` (summary), `cells.csv` (per cell and policy), `operation-variant.json` (the rejected first version), `static-defender.json` (the same grid with `--static-defender`, seed0 77000).

## Arena

The combat lab's arena (one walled or unwalled city, a far-off home capital per side, Hard defender with a live city economy), with a new grid: 3 eras x mixed/melee/shooter forces x 6 or 8 attackers x Walls or not x 1 or 2 garrison units x 0 or 2 melee units screening the approach (2 tiles in front of the city) x starting 4 or 6 tiles out: 288 battles. "Ratio" is attackers per defender, counting each defending unit, the city and its Walls as 1. 144 battles are at ratio 2 or more, 18 of those with a screen. The attacker has a deep treasury so upkeep never disbands the force.

**The repeats are not independent.** Combat has been deterministic since rules 98, and a different seed only changes AI tie-breaks that never moved a result: seeds 1000 and 77000 gave identical numbers. Treat every figure as 288 (or 144) distinct battles, one run each.

Policies: `ai` is Hard's tactical planner pinned on the city (`ScriptedBrain::tactical_orders`, including its Siege purchases); `storm` walks every melee unit into the city each turn and fires every shooter at it; `campaign` is `ScriptedBrain::campaign_orders`: the same planner, members only, no spending, plus a leash (a member never moves farther from the city than both 4 tiles and where it stands).

## Result: the bar is met at 2x, with caveats

Ratio 2 or more (144 battles), live defender:

| | capture | units lost | loss (Production) | turns to capture | forecast within 2 turns | lost half, no capture | trickle deaths | orders leaving the area |
|---|---|---|---|---|---|---|---|---|
| ai | 90.3% | 0.48 | 115 | 4.73 | 89% | 0 | 3 | 184 |
| **campaign** | **91.7%** | **0.41** | **101** | **4.67** | **86%** | **0** | **0** | **0** |
| storm | 87.5% | 0.60 | 120 | 4.82 | n/a | 1 | 4 | 0 |

(Counts per battle: the JSON's counts are over 8 identical repeats, divided by 8 here.)

- With two units screening the approach (18 battles): `campaign` took the city in all 18 with 0.28 units lost (`ai` 94%, 0.33; `storm` 100%, 0.50). Its forecast was within 2 turns in only 56% of these (10 of 18): the forecast misses the screen.
- With a static defender (no city economy, `--static-defender`): `campaign` 91% capture, 0.38 lost, forecast 90%, but one battle lost more than half the force without a capture.
- Below ratio 2 (144 battles) nobody is reliable: `campaign` 44%, `ai` 40%, `storm` 55% with 3.1 units lost. A campaign must say so before it starts, and stop rather than grind.

## What the spike showed

1. **Hard's own planner scatters when a first charge fails.** In `ancient-generic-mixed8-w0-g1m-hp200-flat-d4-scout0` with a screen, `ai` sent four Spearmen at one blocker, then fell back and spread its army across the map for six turns (one Archer walked home) and never took the city (`--trace ... ai --campaign-mode --screen 2`). The leash alone fixes this: the same battle, leashed, takes the city. Without a leash, `ai` gave 184 orders leaving the area per run across the 2x battles; `campaign` 0.
2. **The committed strike operation (`operation.rs`) is the wrong base.** The first `campaign_orders` ran Hard's strike operation with the members as its roster: at ratio 2 or more it took 84% with 1.08 units lost and 42 trickle deaths per run (`operation-variant.json`). The plain planner plus the leash beats it on every measure.
3. Walled cities with no Siege are where campaigns lose units: melee hits the Walls while the shooters are still walking up. The leash does not fix that; the stall rule (stop when the forecast cannot take the city) and the start forecast must.

## Limits

One city on flat open ground; no hills, rivers, forests, roads or chokepoints; screens of 2 units only; no aircraft (not in v1); no reinforcements arriving from elsewhere; the crude unit-count ratio. Phase 2 should add a hills/river row and a 4-unit screen to this grid before shipping.
