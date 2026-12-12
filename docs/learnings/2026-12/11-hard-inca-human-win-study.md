# Hard Inca: what a recorded human Inca win taught (no Inca gene survived held-out)

Date: 2026-12-11. Outcome: no Inca strategy change ships. Eight screens of Inca-only genes were flat or negative once checked on untouched seeds. The one real AI fault the game exposed is a shared siege bug (#1262), fixed separately below.

## The recorded human game (now `tools/sim/fixtures/human-games/inca-1.json`, train split)

A human Inca seat beat five Hard AIs (Sparta, Celts, India, Mongols, Byzantium) on VP at turn 182. The recording replays with 0 hash mismatches on its own engine (`f215970`), so it was cut on master with `hill_suite --extract`.

- Turn 15 war on the Celts; turn 25 the Celtic capital fell to one Warak'aq and one Spearman (one Celtic Spearman defended it) and the Celts were eliminated.
- Walls first in every new city, then Library, Farms and Lumber Mills.
- 11 cities by turn 100 (2 at T25, 5 at T50, 8 at T75). Each Settler founded 3 to 6 turns after it was trained, on sites 3 to 4 hexes from its own cities.
- Never more than about 6 to 8 ground units, upgraded Archer -> Crossbowman -> Arquebusier -> Field Cannon -> Howitzer -> Artillery for 0 Gold in its own cities, plus a few Bombers late.
- Net Food about +11 per city all game; Imperial Granaries (+100) held from about turn 90 to the end; the Food project ran late to keep it.
- 10 VP: six era objectives, Granaries 2, one capital, one Great Work.

## How Hard Inca differed (36 local games, master `d12f137`, Inca in every game)

| at turn 100 | human | Hard Inca |
|---|---:|---:|
| cities | 11 | 4.6 |
| net Food per city | ~11 | ~8 |
| armed units | 6 | 7.4 |
| Settlers trained by T120 | 9 (by T93) | 5.4 |
| turns from Settler to city | 3-6 | median 8, mean 11, p90 25 |

The gap is expansion, not Food per city. Hard Inca's Settler gates failed mostly on `sites_ok` (no counted site at score 60), `pipeline_ok` (two Settlers still walking) and local threat. In the recorded game's own race mode (Hard Inca in the human seat) it reaches about 3 cities by turn 100, because the Celts it never removes fill the land the human settled.

## Gold audit

Every Gold path is inert for a moneyless empire (`funding::runway_of(0, 0)` is `None`, read as fully funded; buys are `NotBuyable`), so none blocks the Inca. What is missing is Food pricing: troop gates only test `inca_net_food() > 0`, no trim on starvation (`settle_insolvency` reads the Gold bankruptcy forecast), the Food project is never chosen (`idle_project` picks Science), and the Food Tribute never joins an Age-card closing plan. A Food-aware troop gate plus the Food idle project measured flat (below), so they are not shipped; they remain candidates if Food ever binds.

## Measurements (`ai-bench.yml`, 6 players, Inca pinned, random opponents from all 13 factions, base `d12f137`, 0 panics)

512-game screens, seeds `7310001..7310512`, Inca baseline `69/512 (13.5%)`:

| arm | Inca wins | flips (McNemar p) | VP share |
|---|---|---|---:|
| A keep settling (`settler_pipeline 3`, `settler_open_cities 8`, `settler_min_site_score 40`, `settler_chain_priority 1500`) | 86/512 (16.8%), +3.3 pp | +56/-39 (p=0.100) | +0.80 pp |
| B A + Food-aware troop gate + Food idle project | 76/512 (14.8%), +1.4 pp | +46/-39 (p=0.515) | +0.54 pp |
| C Food-aware troop gate + Food idle project only | 66/512 (12.9%), -0.6 pp | +27/-30 (p=0.791) | -0.04 pp |
| D early open-prize opening (`early_prize_opening 1`, `conquest_min_cities 0`) | 45/512 (8.8%), -4.7 pp | +27/-51 (p=0.009) | -3.48 pp |
| A2 A + `settler_travel_penalty 8`, `settle_patience 10` | 73/512 (14.3%), +0.8 pp | +46/-42 (p=0.749) | +0.69 pp |

Later screens and the held-out check:

| arm | seeds | Inca wins (base -> cand) | flips (McNemar p) |
|---|---|---|---|
| A held out, 1,024 games | `7420001..` | 15.8% -> 13.5%, -2.3 pp | p=0.084 |
| G Granaries push (Food project in up to half the cities to reach +100 net Food) | `7510001..` | 10.2% -> 5.7%, -4.5 pp | p=0.003 |
| G2 light Granaries push (last 20 Food only, at most 2 cities) | `7510001..` | 0.0 pp | flat |
| L lean peacetime army (`army_hard_extra 0`, `army_military_bonus 0`: 3 Food per extra troop) | `7610001..` | 11.1% -> 11.7%, +0.6 pp | +7/-4 (p=0.549) |

A's +3.3 on the screen seeds reversed on held-out seeds: it was noise. Diverting Production to Food for the Granaries VP costs more than the 2 VP is worth to the AI.

## The real AI fault in the recording: build churn under siege (#1262)

The Celtic capital fell on turn 25 to two units. Traced with the recorded orders (`hill_suite --mode hybrid`):

- T13 the capital started Walls (7 turns). Inca units arrived adjacent on T17, so from then on the Walls could not finish (`rules::cities::walls_work_blocked`: no Walls work while the city is under attack; Production waits). Switching away on T19 was right.
- T24 the emergency pass swapped a Spearman due next turn for an Archer (5 turns away) because the city was forecast to fall and wanted a shooter; T25 the threat pass swapped the Archer back to a Spearman. Nothing finished and the city fell at 19 HP.
- `rome-2` storm (India's capital) shows the same Spearman/Archer swap.

Fix: the emergency pass now keeps a military unit due next turn (the condition has no difficulty guard, so it holds at every level; measured on Hard) even when the city is forecast to fall (before, only when it was not). A civilian or building due next turn still yields to a defender in a falling city: a Settler finished there is lost with the city. Paired test `falling_city_finishes_a_troop_due_next_turn_but_not_a_civilian`. Rerun on this narrowed rule: `inca-1` hybrid conquest still `100% -> 0%`, and the AI's counter-captures rise (hybrid `6.2% -> 34.4%`, storm `12.5% -> 23.4%`); Gate PASS. With it the Celtic capital holds to turn 30 in the traced run (`captures: []`). Measured (`d12f137` -> `7d9e584`): `tools/sim/human_bench.py --mode all` Gate PASS; `inca-1` hybrid conquest (the recorded orders take the Celtic capital) `100% -> 0%` of 64 runs, every other replay row, the checkpoints (`95/224` both) and the proxy unchanged. `rome-2` storm conquest stays `100%`: that run's India capital falls to the Hard Rome stand-in for another reason. 1,024-game all-faction 6-player census (`ai-bench.yml` run `48899779347`, seeds `7710001..7711024`, 0 panics): every faction within `+/-1.1 pp`, no McNemar p below `0.125`; the fix rarely fires in AI-only games. 12/12 determinism pins unchanged.

An earlier attempt that guarded every defensive switch, including Walls, made things worse: it kept blocked Walls that could never finish, so the capital banked 178 Production and built nothing.


## Do not repeat

- Do not protect Walls in production while the city is under attack: they cannot finish then. Check `CityDetail::walls_blocked`.
- Expansion genes for the Inca (A) and a Granaries push (G) both failed held-out or were strongly negative; the human's 11 cities came from removing the Celts early, not from Settler gates.

- Copying the human's early capital grab as an AI opening (arm D) is strongly negative: it worked in the recording because the Celtic capital was nearly empty. The finding there is a Celtic defence gap, not an Inca plan.
- Pushing Settlers to nearer sites and quicker founding (A2) gave back most of A's gain.
- `--ai-params` with `faction_overrides` did not move `hill_suite` race results and the stock dump does not reproduce the no-params built-in AI exactly; test gene changes as code commits on `ai-bench.yml`.
