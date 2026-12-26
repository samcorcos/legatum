# Egypt: 150% versus 200% Nile Food

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

The requested +50% Food rule slows Egypt’s expansion in this small paired probe. It does **not** establish that Egypt is now balanced: Egypt wins one of eight games at 150% versus two of eight at 200%, with all games completed and no simulation panics.

## Method

Eight fresh headless seeds, 439000–439007, each run with both Food multipliers under rules 69. Eight Hard AI seats on the medium map; Egypt, Switzerland, India, Byzantium, Germany, Celts, Mongols and Sparta rotate one seat per game. Thus Egypt appears in each seat once. All other rules, AI parameters and seeds stay fixed. There is no forced turn-limit winner; the safety cap is 1,200 turns. Both arms finish every game before the cap. These are generated simulations, not a supplied player recording.

An initial T200 probe had unfinished games, so the same eight pairs were extended to completed outcomes. Early expansion below uses the common recorded turns, not city counts at differently timed game endings. No extra seeds were selected after seeing results. The simulator was built from this change’s rules-69 gameplay code; only `egypt-nile-food` differs between arms.

## Common-turn observations

| Turn | Mean Egyptian cities, 150% | Mean Egyptian cities, 200% | Paired mean difference |
| --- | ---: | ---: | ---: |
| 25 | 1.875 | 2.375 | -0.500 |
| 50 | 2.750 | 3.750 | -1.000 |
| 75 | 3.750 | 5.125 | -1.375 |
| 100 | 4.375 | 6.125 | -1.750 |

Mean Egyptian VP at T100: **0.875 at 150%**, **2.250 at 200%**. All sixteen runs reach T100. The city and VP differences include the AI’s subsequent decisions and rival responses; they are not measurements of Food yield alone.

## Completed outcomes

| Seed / Egyptian seat | 150% winner (turn) | 200% winner (turn) |
| --- | --- | --- |
| 439000 / 0 | Sparta (226) | Egypt (322) |
| 439001 / 1 | Byzantium (186) | Switzerland (244) |
| 439002 / 2 | Celts (206) | Sparta (219) |
| 439003 / 3 | Celts (275) | India (243) |
| 439004 / 4 | Celts (237) | Switzerland (223) |
| 439005 / 5 | Egypt (181) | Egypt (272) |
| 439006 / 6 | Germany (326) | Celts (266) |
| 439007 / 7 | Germany (281) | India (362) |

Egypt survives to the end in 2/8 versus 6/8 games, respectively. This is also sensitive to each game’s ending time; it is not a common-turn survival comparison. One pair switches from an Egyptian win to a loss, and one is an Egyptian win in both arms. Eight seeds and one fixed roster are far too small to infer a reliable population win rate or satisfy the project’s broad faction-balance target. Athens, the Aztecs and Rome are absent from this roster; held-out maps and human decisions are untested.

## Rule and rounding checks

150% is 25% less gross Food than 200%, but the reduction in buildable surplus can be larger because population upkeep is unchanged. For example, 12 pre-Nile Food with three population yields 18 rather than 24 gross Food, leaving 12 rather than 18 surplus for construction. The city rounds the extra Food down once on its positive Food total. Existing tile-display and settlement estimates round individual tiles; their rounded values need not sum to that city total.

Tests exercise odd and even city Food totals, odd per-tile values, no Production, the unchanged 1:1 surplus conversion, bank preservation while switching to Grow, the exported 150% display value, and settlement-description thresholds at 14/15/29/30 Food. No new compensating penalty or AI retune accompanies this change.

## Reproduce

```sh
cargo build --release -p legatum-sim
for food in 150 200; do
  target/release/legatum-sim --games 8 --seed 439000 --players 8 \
    --factions Egypt,Switzerland,India,Byzantium,Germany,Celts,Mongols,Sparta \
    --rotate-factions --difficulty hard --brain scripted --safety-cap 1200 \
    --threads 2 --rules-experiment egypt-nile-food=$food \
    --label egypt-food-$food-full --out-dir /tmp/egypt-food-results
done
python3 docs/sim-results/egypt-food-150/summarize.py \
  /tmp/egypt-food-results/DATE-egypt-food-150-full.json \
  /tmp/egypt-food-results/DATE-egypt-food-200-full.json
```

Use the binary under your `CARGO_TARGET_DIR` if set. Replace DATE with the run date. `paired.json.gz` retains the derived per-pair outcomes and common-turn values; the summarizer validates the matching seeds, rosters, Hard difficulty, multiplier flags, no panics and uncensored T100 observations before aggregating.
