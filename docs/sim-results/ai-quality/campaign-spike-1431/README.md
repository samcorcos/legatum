# Player campaigns, step 1 spike (#1431)

The question: can Hard's existing combat code, scoped to a group of the player's units and pinned on one city, take that city reliably enough to hand it to the player as a "campaign"?

The bar was fixed before the run (issue #1431). It applies to battles where the attacker has at least 2x local strength:

- capture rate of at least 90%;
- units lost no worse than the forced `storm`;
- no battle that loses more than half the force without a capture;
- zero orders leaving the campaign area (measured here as the **destination radius only**: a move order to a tile farther from the city than both 3 tiles and the unit's starting distance. The approach corridor in #1431's wording is not checked);
- a starting forecast whose capture turn is within 2 turns of the outcome in at least 80% of **all** battles. A battle with no forecast counts as a miss.

Run: `cargo run --release -p legatum-sim --example combat_lab -- --campaign-compare DIR --repeats 1` (a few seconds on 4 cores), on master `5966ee65` plus this branch.

Files:

- `campaign-compare.json`: the summary, live defender.
- `static-defender.json`: the same grid with `--static-defender`.
- `cells.csv`: one row per cell and policy.
- `operation-variant.json`: the rejected first version, run on the earlier 288-battle grid (no bystander dimension, 4 repeats). It uses the first aggregator, so its `forecast_within_2` counts only battles that had a forecast. Its capture and loss figures (84%, 1.08 units lost at ratio 2 or more) are comparable; its forecast figure is not.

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
- `campaign`: `ScriptedBrain::campaign_orders`. This is the same planner, with orders for members only and no spending. A **leash** stops a member moving farther from the city than both 4 tiles and where it stands now. Its forecast is `ScriptedBrain::campaign_forecast`: the siege forecast run for exactly the members, each from its own assault tile within a 30-turn march (Hard's own probe uses a much shorter approach window).

## Result

**Like-for-like comparison: the 144 battles at ratio 2 or more with no bystander**, live defender. The bystander cohort is not used to compare policies: `storm` walks every melee unit into the city, so it can order the bystander too, while its loss tally counts only the force. `ai` can also use it.

| | capture | units lost | forecast given | forecast within 2 turns (of all battles) | lost half, no capture | moves beyond the radius | orders to non-members |
|---|---|---|---|---|---|---|---|
| ai | 90.3% | 0.48 | 50% | 44% | 0 | 184 | n/a |
| **campaign** | **91.7%** | **0.41** | **100%** | **86.8%** | **0** | **0** | **0** |
| storm | 87.5% | 0.60 | n/a | n/a | 1 | 0 | n/a |

Bar by bar, at 2x with a live defender and no bystander: capture 91.7% (needs 90%: pass); units lost 0.41 against storm's 0.60 (pass); battles losing half the force without a capture 0 (pass); moves beyond the destination radius 0 (pass; the approach corridor is unverified); forecast within 2 turns in 86.8% of all 144 battles (needs 80%: pass). The 72 of these that start 6 out are included: every battle has a forecast.

**The bystander pairs.** Each of those 144 battles has a twin with an own non-member unit standing just behind the force. Across the 144 pairs, the campaign's capture, starting forecast and forecast hit are identical, and it never orders the bystander. Units lost differ in 7 pairs and capture time in 5: the bystander changes the battle around it even though the campaign does not order it. Over all 288 battles at 2x the campaign's figures are 91.7% capture, 0.43 units lost and 86.8% forecast hits.

With a static defender (`static-defender.json`), capture is 91.0% and the forecast is right in 90.3%, but 2 battles lose more than half the force without a capture, so that bar **fails** there.

The caveats:

- **Forecast with a screen.** With two blockers in front of the city (36 battles at 2x, with and without the bystander), the campaign took all 36, but its forecast was within 2 turns in only 26 (72%). All 10 misses are optimistic: the forecast said turn 3 to 5 and the capture came on turn 7 or 8. It does not foresee the time spent clearing the screen.
- **Below 2x the forecast is over-optimistic.** Across 288 battles the campaign takes 44% of cities, yet its forecast promises a capture in every battle and is right in only 21%. A player-facing start card must not rely on it below 2x until it can also say "this force cannot take it".
- **The first published figure was wrong.** It said the forecast was right in 86% of battles. It was computed only over battles that had a forecast: the old probe gives none when the force starts more than its approach window away, which here meant every battle starting 6 out. Over all battles it was 43%. The aggregator now reports coverage (`forecast_coverage`), accuracy over all battles (`forecast_within_2_of_all`), and accuracy among forecasts only (`forecast_within_2_of_forecasts`).

## What the spike showed

1. **Hard's own planner scatters when a first charge fails.** In `ancient-generic-mixed8-w0-g1m-hp200-flat-d4-scout0` with a screen, `ai` sent four Spearmen at one blocker. It then fell back and spread its army across the map for six turns: one Archer walked home, and it never took the city. Replay it with `--trace ... ai --campaign-mode --screen 2`. The leash alone fixes this: the same battle, leashed, takes the city.
2. **The committed strike operation (`operation.rs`) is the wrong base.** The first `campaign_orders` ran Hard's strike operation with the members as its roster. At ratio 2 or more it took 84% of cities, lost 1.08 units per battle, and had many trickle deaths (`operation-variant.json`). The plain planner plus the leash beats it on every measure.
3. **A non-member nearby is never ordered and does not change the forecast or the capture.** Across the 144 bystander pairs, capture, starting forecast and forecast hit are identical; units lost differ in 7 pairs and capture time in 5. Its forecast counts only members; a unit test pins that.
4. **Walled cities with no Siege are where campaigns lose units.** Melee hits the Walls while the shooters are still walking up. The leash does not fix that. The stall rule (stop when the forecast cannot take the city) and the start forecast must.

## Limits

- One city on flat open ground: no hills, rivers, forests, roads or chokepoints.
- Screens of 2 units only.
- No aircraft (not in v1).
- No reinforcements arriving from elsewhere.
- The crude unit-count ratio.

Before player controls ship, phase 2 should add these to the grid: a hills row, a river row, a 4-unit screen, and a forecast that says "cannot" below 2x.

## Phase 2: player campaigns (rules 131)

The start forecast was dropped: campaigns are a late-game convenience for an army already strong enough, so the game does not predict the outcome. The phase 2 rows (hills, river, 4-unit screen) were not added at the time (they are now: see "Hills, river and 4-unit screens" below); the lab was still the flat 144-battle grid at 2x or more with no bystander, plus the below-2x cells.

Campaign members now join through `campaigns::apply` and keep the core's campaign record, so the lab measures the **Prepared assault** bonus (+25% base strength on attacks for the first 2 turns of fighting, once the army has gathered within 3 tiles). `combat_lab --campaign-compare --no-prepared` turns the bonus off.

| Variant (ratio 2 or more, no bystander) | Capture | Units lost per battle |
| --- | --- | --- |
| Spike planner, no bonus | 91.7% | 0.41 |
| Members wait to gather (no bonus) | 86.8% | 0.68 |
| Members wait to gather + bonus | 92.4% | 0.56 |
| Wait on the outer ring | 89.6% | 0.66 |
| Wait only near stragglers + bonus | 92.4% | 0.52 |
| Wait only near stragglers, no bonus | 88.2% | 0.67 |
| **No waiting + bonus (shipped)** | **93.1%** | **0.37** |

Below 2x the shipped variant takes 48.6% of cities (spike 44.1%) and loses 2.10 units per battle (spike 2.12). With a 2-unit screen it took every city and lost 0.17 units per battle.

What it showed: making the planner hold members back until the army gathers cost captures and units in every form tried. Letting Hard's planner mass as it does and rewarding an army that arrives together adds 1.4 points of capture at 2x and 4.5 points below it, a nudge that does not decide battles.

## Idle members march (2026-12-11)

Hard's planner could keep a campaign member back as a city's garrison (a `SkipUnit` order), so the unit never joined the march. `ScriptedBrain::campaign_plan` now sends any member outside the gathering ring that got no move, attack or pillage at the city. Same lab (`--campaign-compare --repeats 1`):

| Ratio 2 or more, no bystander | Capture | Units lost per battle |
| --- | --- | --- |
| Before (shipped in rules 131) | 93.1% | 0.37 |
| Idle members march | 93.8% | 0.42 |

Below 2x: 46.9% captured (was 48.6%), 2.25 units lost (was 2.10). Within one or two battles of 144 either way; the change is for members the planner left standing, which the lab's open-field starts rarely produce.

## Hills, river and 4-unit screens (2026-12-11, #1476)

`combat_lab --campaign-compare` now takes `--campaign-ground flat,hills,river`, `--campaign-sizes` and `--campaign-screens`. The defaults (flat, armies of 6 and 8, screens of 0 and 2) are the 576 cells above and give the same numbers (93.1% capture, 0.37 lost at 2x or more with no bystander). The new rows:

`combat_lab --campaign-compare DIR --repeats 1 --campaign-ground hills,river --campaign-sizes 6,8,12 --campaign-screens 0,2,4` (2,592 battles, about a minute on 4 cores, master `5289425b9`, rules 137). Summary in [`hills-river-screen4.json`](hills-river-screen4.json). Hills: the city and its ring stand on Hills. River: a river one column west of the city, crossed only at a two-tile ford. The 4-unit screen counts in the crude ratio, so 2x or more with it needs the 12-unit armies.

Capture / units lost per battle, ratio 2 or more unless the row says otherwise:

| Cells | Battles | Hard planner (`ai`) | Campaign | Storm |
| --- | --- | --- | --- | --- |
| Hills, no Walls | 360 | 19.4% / 0.41 | 40.0% / 0.56 | 96.7% / 0.57 |
| Hills, walled | 252 | 8.3% / 1.15 | 23.0% / 2.35 | 75.4% / 2.23 |
| River, no Walls | 360 | 66.1% / 0.62 | 85.3% / 0.94 | 80.6% / 1.29 |
| River, walled | 252 | 21.0% / 2.17 | 18.3% / 3.60 | 0.8% / 4.38 |
| 4-unit screen, 2x or more | 72 | 27.8% / 0.56 | 55.6% / 0.53 | 87.5% / 0.79 |
| 4-unit screen, below 2x | 792 | 6.7% / 1.61 | 16.2% / 3.50 | 46.2% / 3.77 |

What it shows:

- **A campaign against a hill city mostly stalls.** On flat ground the campaign takes 93% at 2x; on Hills with no Walls it takes 40%, while walking every unit in (storm) takes 97% for about the same losses. In a traced battle (`--trace ancient-generic-mixed6-w0-g1m-hp200-hills-d6-scout0 1000 campaign --campaign-mode`), six full-health units reach the city's ring on turn 3 against one Spearman and then all get `SkipUnit` for the remaining nine turns. The same cell on flat ground is taken on turn 4. "Idle members march" does not cover this, because the members are already inside the gathering ring. In the game the stall notice hands the army back after 2 turns, so the player loses time, not units.
- **Hard's own planner has the same gap**, worse: 19% on unwalled hill cities at 2x. That matters beyond campaigns, since Hard uses this planner in every war. In the traced cell it never saw the city's units from 6 tiles out (Hills block sight; `city_visible: false`).
- **Rivers are fine without Walls** (campaign 85%, better than storm), but a walled city behind a ford holds against everything: storm throws units into it (0.8% captured, 4.4 lost).
- **4-unit screens** cut every policy hard; the campaign still beats Hard's planner there.
- Forecast columns in the JSON are the spike's `campaign_forecast`, which no player feature uses.

Next step (an AI decision change, so it goes through the hill-climb gate): find why the planner holds a full-health army adjacent to a weakly held hill city, then re-run these rows and the paired human gate.

## Hill cities: the sighting step (#1521)

Cause of the hill stall: the march sends one unit two tiles from the city to see it, but Hills round the city block the view from two tiles out, so the city never became visible and the assault planner never ran. The sighting step now picks a tile with a clear line to the city (ring 2 when one exists, else beside it). Same command as above, ratio 2 or more, capture / units lost per battle (summary in [`hills-river-screen4-sighting.json`](hills-river-screen4-sighting.json)):

| Cells | Hard planner before | after | Campaign before | after |
| --- | --- | --- | --- | --- |
| Hills (walled and not) | 14.9% / 0.72 | 40.5% / 0.78 | 33.0% / 1.29 | 63.6% / 1.11 |
| River | 47.5% / 1.26 | 47.5% / 1.26 | 57.7% / 2.04 | 57.7% / 2.04 |
| 4-unit screen | 27.8% / 0.56 | 37.5% / 0.57 | 55.6% / 0.53 | 72.2% / 0.53 |

The flat 576-cell default is identical (campaign 93.4% / 0.41 at 2x). Storm still takes 88% on Hills. Unexplored tiles count as open ground for the line check (treating them as walls sent units beside cities on flat ground in full games); the lab rows above are the same either way (rechecked on master `5ca1621`).

## Strict leash (2026-12-12)

A recorded game showed two of three members beside a walled city sent 4 tiles back onto another target's strike (the old leash allowed any move ending within 4 tiles). Now a member at 50 health or more never moves farther from the city than it stands, and one whose move that drops goes at the city instead; a member below 50 keeps the planner's move, so it can pull back to heal. Same command, default cells, 4 repeats (2,304 fights a policy; master's own numbers have moved since the rows above, so compare the two columns only; summary in [`strict-leash.json`](strict-leash.json)):

| Campaign | master | strict leash |
| --- | --- | --- |
| All cells: capture / units lost | 69.8% / 1.31 | 72.7% / 1.55 |
| Ratio 2 or more | 87.2% / 0.42 | 87.5% / 0.43 |
| Ratio below 2 | 52.4% / 2.20 | 58.0% / 2.66 |

Leashing hurt members too and sending them at the city gave 85.4% / 0.46 at ratio 2 or more; leashing everyone and never sending them gave 87.2% / 0.47 and only 56.2% below 2.

## Look-ahead (2026-12-12)

Campaigns now search their battle (`ScriptedBrain::campaign_search_plan`): once one of the player's fighting units is within 2 tiles of the city and a member is within 3, the training battle search tries other orders for each member within 3 tiles and plays each candidate up to 8 turns ahead on a state built from the player's view, with members continuing as the campaign in the rollouts. Its orders carry the campaign leash: a member at 50 HP or more never moves farther from the city than it stands and never sits out a turn the planner has it act (`leash_search_orders`). Command: `combat_lab --campaign-compare OUT --repeats 2 --campaign-search 512` (the game's own `campaign_search_config` with no clock cap; further values override horizon, capture percent, turn weight and rollouts per candidate); the default cells, 1,152 fights a policy (summary in [`lookahead.json`](lookahead.json)):

| Campaign | stopgap (master) | look-ahead (shipped) |
| --- | --- | --- |
| All cells: capture / units lost / turns to capture | 72.7% / 1.55 / 5.40 | 77.4% / 1.25 / 5.32 |
| Ratio 2 or more | 87.5% / 0.43 / 4.78 | 88.9% / 0.34 / 4.65 |
| Ratio below 2 | 58.0% / 2.66 / 6.32 | 66.0% / 2.17 / 6.21 |

Quick checks on a quarter of the cells (144 fights a policy, stride 4):

| Variant | All: capture / lost | Ratio 2 or more | Below 2 |
| --- | --- | --- | --- |
| Stopgap | 69.4% / 1.55 | 86.1% / 0.42 | 52.8% / 2.68 |
| Turn = 15 (Hard's) | 70.8% / 1.19 | 83.3% / 0.29 | 58.3% / 2.08 |
| Turn = 600, idle healthy members allowed | 78.5% / 1.19 | 90.3% / 0.33 | 66.7% / 2.06 |
| Turn = 600, idle healthy members leashed (shipped) | 77.1% / 1.19 | 88.9% / 0.32 | 65.3% / 2.07 |

At Hard's own turn weight the search held units back to spare wounds and took fewer cities at ratio 2 or more: its rollouts can't see the defender's Gold, so they expect the city to fall sooner than it does. Allowing a healthy member to sit out took slightly more cities in the lab, but on the recorded Allahabad campaign (`crates/ai/tests/fixtures/campaign-leash-t131.md`) it held a full-health Rifleman back on two turns and took the city a turn later; with idle healthy members leashed, all three attack each turn and the city falls on the second assault turn, no member lost (`campaign_look_ahead_takes_the_city_in_two_assaults`).

An earlier version of this section reported a 64-rollout budget. That budget ran out during the search's baseline stage (each starting plan, up to four, is scored on 64 rollouts first), so it never tried an alternative and played the planner's orders; its numbers came from an uncommitted build and are withdrawn.
