# Hard Switzerland R2: Expansion, Science, Core Infra, and Earlier 5k Gold Compounding

Date: 2026-12-11. Closes #1517 (PR #1518, branch `gemini/switzerland-ratchet-s2`, Hard Switzerland only — zero `crates/core` edits, `-6` net production and total lines in `crates/ai/`, Easy/Normal and non-Switzerland lobbies unchanged).

## Diagnosis

In the post-Inca-R2 1,024-game 6-player FFA census (`48782614956`), Switzerland ranked `#12` of 13 at `13.6%` (`61/449`). Shard telemetry showed Switzerland surviving well (`73.6%`) but trailing on mid-game cities (`4.36` at T100, `5.66` at end), VP (`4.02`), and its 5,000-Gold National Reserve (`~10%` completion) due to legacy low `Knobs` (`expansion = 59`, `science = 34`, `aggression = 11`), sub-100 building/research weights (`production_building_percent = 96`, `research_economy_percent = 78`, `research_military_percent = 59`), and spending spare Gold before Swiss interest could compound.

## What Changed

- `crates/ai/src/params.rs`: adds `HARD_SWITZERLAND_BASE_KNOBS = (80, 58, 85, 100, 20)` in `builtin_base` and Hard-only `BUILTIN_HARD_FACTION_DECISIONS` entries (`army_hard_extra = 2`, `second_front_temperament = -50`, `production_building_percent = 120`, `research_economy_percent = 110`, `research_military_percent = 95`, `settler_open_cities = 6`, `settler_chain_priority = 1200`, `settler_min_site_score = 40`, `surplus_purchase_percent = 100`), plus compacts adjacent verbose doc comments (`-6` net lines in `crates/ai/`).
- `crates/ai/src/production.rs`: adds Hard Switzerland to `hard_core_infra` (Production, Science, Gold, and Food buildings).
- `crates/ai/src/search/win_plan.rs`: adds `Faction::Switzerland` to multi-front `dogpile_peace` and lowers the peacetime National Reserve saving threshold (`swiss_peace_save`) from `gold >= 2_500 && gold + net_gpt * 25 >= hoard` to `gold >= 1_200 && gold + net_gpt * 40 >= hoard`.

## Verification (`ai-bench.yml`, 6-player FFA, all 13 `Faction::ALL` factions, 0 panics)

Measured at candidate `e68dbfe5cff1868054d51b5b201be9f92ab53ce3` vs pinned `origin/master 1dc2b651b1ed181b0bbc87426539d93547b8a784` (rules 137; subsequent rebase onto `5289425b9` adds only UI text/dispatch polish):

- **512-game fresh screen** (`ai-bench.yml` run `48793180582`, `players=6`, `include_faction=Switzerland`, seeds `9110001..9110512`, 0 panics): Switzerland `71/512 (13.9%) -> 84/512 (16.4%)`, observed `+2.5 pp` (`+58/-45`, McNemar `p = 0.237`, `VP Share Δ +0.32 pp`).
- **1,024-game untouched held-out** (`ai-bench.yml` run `48796227978`, `players=6`, `include_faction=Switzerland`, seeds `9960001..9961024`, 0 panics): Switzerland `142/1,024 (13.9%) -> 153/1,024 (14.9%)`, observed `+1.1 pp` (`+97/-86`, McNemar `p = 0.460`, `VP Share Δ +0.09 pp`).
- **Pooled 1,536 paired games across both fresh banks:** `213/1,536 (13.9%) -> 237/1,536 (15.4%)`, observed `+1.6 pp` (`+155/-131`), positive `VP Share Δ` on both banks, `0` panics. All `12/12` `determinism` tape pins remain unchanged.
