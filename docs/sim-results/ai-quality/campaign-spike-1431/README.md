# Player campaigns, step 1 spike (#1431)

The question: can Hard's existing combat code, scoped to a group of the player's units and pinned on one city, take that city reliably enough to hand it to the player as a "campaign"?

The bar was fixed before the run (issue #1431). It applies to battles where the attacker has at least 2x local strength:

- capture rate of at least 90%;
- units lost no worse than the forced `storm`;
- no battle that loses more than half the force without a capture;
- zero orders leaving the campaign area;
- a starting forecast whose capture turn is within 2 turns of the outcome in at least 80% of **all** battles. A battle with no forecast counts as a miss.

Run: `cargo run --release -p legatum-sim --example combat_lab -- --campaign-compare DIR --repeats 1` (a few seconds on 4 cores), on master `5966ee65` plus this branch.

Files:

- `campaign-compare.json`: the summary, live defender.
- `static-defender.json`: the same grid with `--static-defender`.
- `cells.csv`: one row per cell and policy.
- `operation-variant.json`: the rejected first version. It uses the first aggregator, so its `forecast_within_2` counts only battles that had a forecast.

## Arena

The arena is the combat lab's: one city, walled or unwalled, a far-off home capital per side, and a Hard defender with a live city economy. The new grid varies:

- era: 3 eras;
- army: mixed, melee or shooter forces of 6 or 8 attackers;
- city: Walls or none, with 1 or 2 garrison units;
- screen: 0 or 2 melee units screening the approach, 2 tiles in front of the city;
- start: 4 or 6 tiles out;
- bystander: with or without one own melee unit that is **not** in the campaign, standing just behind the force.

That makes 576 battles.

"Ratio" is attackers per defender. Each defending unit, the city and its Walls count as 1; the bystander is not counted. 288 battles are at ratio 2 or more: 36 with a screen, 144 starting 6 out and 144 with a bystander. The attacker has a deep treasury, so upkeep never disbands the force.

**The lab is deterministic.** Combat has been deterministic since rules 98, and other seeds gave identical results. So every battle is run once, and every figure below is a count of distinct battles.

Policies:

- `ai`: Hard's tactical planner pinned on the city (`ScriptedBrain::tactical_orders`, including its Siege purchases). Its forecast is the lab's existing probe (`probe_city_assault`).
- `storm`: every melee unit walks into the city each turn, and every shooter fires at it.
- `campaign`: `ScriptedBrain::campaign_orders`. This is the same planner, with orders for members only and no spending. A **leash** stops a member moving farther from the city than both 4 tiles and where it stands now. Its forecast is `ScriptedBrain::campaign_forecast`: the siege forecast run for exactly the members, each from its own assault tile however far it starts.

## Result

At ratio 2 or more (288 battles), live defender:

| | capture | units lost | forecast given | forecast within 2 turns (of all battles) | lost half, no capture | orders leaving the area | orders to non-members |
|---|---|---|---|---|---|---|---|
| ai | 94.1% | 0.50 | 50% | 47% | 0 | 344 | n/a |
| **campaign** | **91.7%** | **0.43** | **100%** | **86.8%** | **0** | **0** | **0** |
| storm | 93.1% | 0.57 | n/a | n/a | 1 | 0 | n/a |

**Every bar is met at 2x with a live defender.** The caveats:

- **Forecast with a screen.** With two blockers in front of the city (36 battles), the campaign took all 36, but its forecast was within 2 turns in only 26 (72%). It does not foresee the time spent clearing the screen.
- **Static defender.** With no city economy (`static-defender.json`), the campaign took 91% of 288 battles and its forecast was right in 90%. But 2 battles lost more than half the force without a capture, which misses the "zero" bar.
- **Below 2x the forecast is over-optimistic.** Across 288 battles the campaign takes 44% of cities, yet its forecast promises a capture in every battle and is right in only 21%. A player-facing start card must not rely on it below 2x until it can also say "this force cannot take it".
- **The first published figure was wrong.** It said the forecast was right in 86% of battles. It was computed only over battles that had a forecast: the old probe gives none when the force starts more than its approach window away, which here meant every battle starting 6 out. Over all battles it was 43%. The aggregator now reports coverage (`forecast_coverage`), accuracy over all battles (`forecast_within_2_of_all`), and accuracy among forecasts only (`forecast_within_2_of_forecasts`).

## What the spike showed

1. **Hard's own planner scatters when a first charge fails.** In `ancient-generic-mixed8-w0-g1m-hp200-flat-d4-scout0` with a screen, `ai` sent four Spearmen at one blocker. It then fell back and spread its army across the map for six turns: one Archer walked home, and it never took the city. Replay it with `--trace ... ai --campaign-mode --screen 2`. The leash alone fixes this: the same battle, leashed, takes the city.
2. **The committed strike operation (`operation.rs`) is the wrong base.** The first `campaign_orders` ran Hard's strike operation with the members as its roster. At ratio 2 or more it took 84% of cities, lost 1.08 units per battle, and had many trickle deaths (`operation-variant.json`). The plain planner plus the leash beats it on every measure.
3. **A non-member nearby changes nothing.** The campaign's result is identical with and without the bystander, and it never ordered the bystander. Its forecast counts only members; a unit test pins that.
4. **Walled cities with no Siege are where campaigns lose units.** Melee hits the Walls while the shooters are still walking up. The leash does not fix that. The stall rule (stop when the forecast cannot take the city) and the start forecast must.

## Limits

- One city on flat open ground: no hills, rivers, forests, roads or chokepoints.
- Screens of 2 units only.
- No aircraft (not in v1).
- No reinforcements arriving from elsewhere.
- The crude unit-count ratio.

Before player controls ship, phase 2 should add these to the grid: a hills row, a river row, a 4-unit screen, and a forecast that says "cannot" below 2x.
