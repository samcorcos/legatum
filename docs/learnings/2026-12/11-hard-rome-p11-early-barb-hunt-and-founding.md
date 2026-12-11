# Hard Rome P11: Faster Early Barbarian XP Farming and Peacetime City Founding

Date: 2026-12-11. Refs #1049 (PR #1496, branch `gemini/rome-ratchet-p11`, Hard Rome only — zero `crates/core` edits, `-10` net production and total lines in `crates/ai/`, Easy/Normal and non-Rome lobbies unchanged).

## Diagnosis

Forensic telemetry from the 1,024-game 6-player FFA census (`48782614956`) comparing winning vs. losing Hard Rome games revealed a sharp early-expansion cliff: winning Rome games founded an average of `2.22` cities by Turn 50 (`4.33` by Turn 100, reaching `6.33` total cities at T100), whereas alive-loss Rome games founded only `1.20` cities by Turn 50 (`2.70` by Turn 100, stalling at `3.50` total cities at T100). Because Rome cannot build Settlers, throttling early Barbarian XP hunting (only 2 hunters within 7 hexes before T45) and holding 3 units at peace before founding cities `#3–#5` kept Rome stuck at 3 cities.

## What Changed

- `crates/ai/src/military.rs` (`rome_barbarian_xp_hunt` Pass B): while Hard Rome has `< 4` cities and is at peace with rival empires, raises the Barbarian XP hunter cap from `2 -> 3` and widens the pre-T45 search radius (`max_walk 7 -> 12`, `max_home 10 -> 14`).
- `crates/ai/src/rome_found_now.rs` (`plan_rome_found_now`): lowers the unthreatened peacetime standing-army floor from `planned_cities.clamp(1, 3)` to `planned_cities.clamp(1, 2)` while `planned_cities < 5`, letting newly promoted veterans found cities `#3–#5` immediately instead of sitting idle at peace; tightens the module doc header (`-10` net lines in `crates/ai/`).

## Verification (`ai-bench.yml`, 6-player FFA, all 13 `Faction::ALL` factions, 0 panics)

Measured at candidate `62280c2da22780d083d6216c229e9c41f09030ae` vs pinned `origin/master 04a1cd3a503ce7afceeac04af5cafbab7b823ec4` (rules 137; subsequent rebase onto `5289425b9` adds only a UI campaign-dispatch glide):

- **512-game fresh screen** (`ai-bench.yml` run `48792736933`, `players=6`, `include_faction=Rome`, seeds `8610001..8610512`, 0 panics): Rome `62/512 (12.1%) -> 68/512 (13.3%)`, observed `+1.2 pp` (`+11/-5`, McNemar `p = 0.210`, `VP Share Δ +0.09 pp`).
- **1,024-game untouched held-out** (`ai-bench.yml` run `48795318871`, `players=6`, `include_faction=Rome`, seeds `9710001..9711024`, 0 panics): Rome **`127/1,024 (12.4%) -> 145/1,024 (14.2%)`, `+1.8 pp` (`+14.2%` rel, flips `+29/-11`, exact McNemar `p = 0.006`, `VP Share Δ +0.27 pp`)**.
- **Pooled 1,536 paired games across both fresh banks:** `189/1,536 (12.3%) -> 213/1,536 (13.9%)`, `+1.6 pp` (`+40/-16`), positive `VP Share Δ` on both banks, `0` panics. All `12/12` `determinism` tape pins remain unchanged.

## What Failed (Do Not Repeat)

- **Loosening mid-game war discipline (`strike_eagerness=0`, `campaign_commit=150`, `war_commit_ratio=105`, `recover_hp=50`):** dropped Rome `-2.1 pp` (`62/512 -> 51/512`, `48789837586`) and fed neighbors.
- **Macro knob/building weight shifts (`v25–v28`):** scored `+1.0 pp` on 512g screen but came back flat (`114/1,024 -> 114/1,024`, `VP Share Δ -0.45 pp`) on 1,024g held-out (`48782253812`).
- **Blocking all `rome_second_war` declarations while at war (`v29`):** dropped Rome `-0.6 pp` (`48786865858`) by preventing soft-target pivots during stale walled wars.
