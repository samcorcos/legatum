# Hard Inca R3: keep settling (lessons from a recorded human Inca win)

Date: 2026-12-11. Hard Inca only: zero `crates/core` edits, net `0` lines in `crates/ai/`, Easy/Normal and non-Inca lobbies unchanged.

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

## What changed

`params.rs` `BUILTIN_HARD_FACTION_DECISIONS`, Hard Inca: `settler_pipeline 3`, `settler_open_cities 8`, `settler_min_site_score 40`, `settler_chain_priority 1500` (the Swiss playbook-3 expansion values). Line budget: removed two no-op Hard entries (Aztecs `army_hard_extra 2`, Rome `peace_lean 60`, both equal to their defaults) and shortened three stale Inca comments that still described the removed +25% Production and the old +50 Granaries target.

## Measurements (`ai-bench.yml`, 6 players, Inca pinned, random opponents from all 13 factions, base `d12f137`, 0 panics)

512-game screens, seeds `7310001..7310512`, Inca baseline `69/512 (13.5%)`:

| arm | Inca wins | flips (McNemar p) | VP share |
|---|---|---|---:|
| A keep settling (shipped) | 86/512 (16.8%), +3.3 pp | +56/-39 (p=0.100) | +0.80 pp |
| B A + Food-aware troop gate + Food idle project | 76/512 (14.8%), +1.4 pp | +46/-39 (p=0.515) | +0.54 pp |
| C Food-aware troop gate + Food idle project only | 66/512 (12.9%), -0.6 pp | +27/-30 (p=0.791) | -0.04 pp |
| D early open-prize opening (`early_prize_opening 1`, `conquest_min_cities 0`) | 45/512 (8.8%), -4.7 pp | +27/-51 (p=0.009) | -3.48 pp |
| A2 A + `settler_travel_penalty 8`, `settle_patience 10` | 73/512 (14.3%), +0.8 pp | +46/-42 (p=0.749) | +0.69 pp |

HELDOUT_PLACEHOLDER

## Do not repeat

- Copying the human's early capital grab as an AI opening (arm D) is strongly negative: it worked in the recording because the Celtic capital was nearly empty. The finding there is a Celtic defence gap, not an Inca plan.
- Pushing Settlers to nearer sites and quicker founding (A2) gave back most of A's gain.
- `--ai-params` with `faction_overrides` did not move `hill_suite` race results and the stock dump does not reproduce the no-params built-in AI exactly; test gene changes as code commits on `ai-bench.yml`.
