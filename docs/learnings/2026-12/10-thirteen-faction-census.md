# Census of all thirteen factions on rules 130

Date: 2026-12-10. Refs #1410. Report: `docs/sim-results/2026-12-10-census-thirteen-factions-rules130.md` (1,040 Hard games, `--all-factions`, seed 9311003, master `117c02053`, 0 panics).

1. **The spread narrowed, and the Inca are now the outlier.** Per-seat win rate runs from India 18.3% and Russia 17.7% down to Rome 9.4% and the Inca 5.9%: a 3.1x best-to-worst ratio (pillar 8 asks for 1.5x). Without the Inca it is 1.9x. The rules 88 census on the same seed had 4.3x over eleven factions (Celts 23.7%, Rome 5.5%); the Celts are now mid-table at 13.1%.
2. **Games run much longer.** Mean length is 281.6 turns (median 273) against 207.4 (median 204) on rules 88, and every game reaches the World War era. Capital wins are 1.7% (0.2% on rules 88); three games hit the turn-500 limit.
3. **`ai-bench.yml` cannot run this census.** A full `--all-factions` cycle is 8 x the faction count: 104 games with 13 factions, above the workflow's 100-games-per-shard cap (#1280). Run locally: 1,040 games took 99 minutes on 4 cores (about 5.7 s of wall time per game at 4 threads). Two runs launched into the same log file at once halve each other's speed; check `ps` before starting a second.
4. **1,040 games is half the pillar's 2,000.** Each faction has 640 seats, so a 10% win rate carries roughly a 1.2-point standard error. Read rank gaps under 2 points as ties.
