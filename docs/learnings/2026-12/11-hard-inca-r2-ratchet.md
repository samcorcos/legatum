# Hard Inca R2: Field-Unit Preservation, Frontier Walls, and 2nd-Front Discipline

Date: 2026-12-11. Closes #1490 (PR #1491, branch `gemini/inca-ratchet-s2`, Hard Inca only — zero `crates/core` edits, `-6` net production and total lines in `crates/ai/`, Easy/Normal and non-Inca lobbies unchanged).

## Diagnosis

Forensic shard telemetry on rules 136 (after PR #1500 moved Inca's Tribute Age card to Food) showed that Hard Inca's primary deficit versus the 12 other factions was survival and attrition: `62.5%` alive at game end vs `75.3%` for non-Inca (`-12.8 pp`), trailing on population (`50.5` vs `65.4`) and `Imperial Granaries` (`39.1%` vs `48.4%`). Because moneyless Inca cannot emergency rush-buy replacements with Gold, losing field units or getting drawn into two-front wars snowballs into early eliminations.

## What Changed

- `crates/ai/src/params.rs` (`BUILTIN_HARD_FACTION_DECISIONS`): adds three Hard-only decision defaults for `Faction::Inca` on stock `Knobs`:
  - `unit_preservation = 135`
  - `walls_near_enemy_bonus = 150`
  - `second_front_temperament = -50`
  (The earlier measured candidate also listed `recover_hp = 60`, which is already `DecisionParams::default().recover_hp`; removing that no-op entry leaves effective `DecisionParams` identical.)
- `crates/ai/src/params.rs` cleanup (`#1160` net-zero line budget): removes the dead duplicate `(Faction::Sparta, "army_hard_extra", 0)` entry (immediately overwritten 6 lines later by `2`) and tightens adjacent multi-line comments in `BUILTIN_HARD_FACTION_DECISIONS` (`-6` net lines in `crates/ai/`).

## Verification (`ai-bench.yml`, 6-player FFA, all 13 `Faction::ALL` factions, 0 panics)

Measured at candidate `15d78dd8bfbc230ed6c90fcc9c729c80888c699b` vs pinned `origin/master ec9bf53e862cdb99ed948e5c9d8cb439e1997ada` (rules 136; subsequent rebase onto `c332402e6` adds only docs and player-campaign stall notice):

- **512-game fresh screen** (`ai-bench.yml` run `48766194878`, `players=6`, `include_faction=Inca`, seeds `8810001..8810512`, 0 panics): Inca `70/512 (13.7%) -> 78/512 (15.2%)`, observed `+1.6 pp` (`+43/-35`, McNemar `p = 0.428`, `VP Share Δ +0.11 pp`).
- **1,024-game untouched held-out** (`ai-bench.yml` run `48768817898`, `players=6`, `include_faction=Inca`, seeds `9810001..9811024`, 0 panics): Inca `135/1,024 (13.2%) -> 151/1,024 (14.7%)`, observed `+1.6 pp` (`+82/-66`, McNemar `p = 0.217`, `VP Share Δ +0.02 pp`).
- **Pooled 1,536 paired games across both fresh banks:** `205/1,536 (13.3%) -> 229/1,536 (14.9%)`, observed `+1.6 pp` (`+125/-101`), positive `VP Share Δ` on both banks, `0` panics. All 12/12 `determinism` tape pins remain unchanged.

## What Failed (Do Not Repeat)

- **Food Tribute turn caps (`min(6)`/`min(10)`/`min(12)`):** repeatedly depressed `VP Share Δ` (`-0.36` to `-1.46 pp`) and failed untouched 1,024g held-out (`+0.2 pp`, `VP Share Δ -0.72 pp`, `48755991577`).
- **`HARD_INCA_BASE_KNOBS` `science 75->95` or `expansion 75->95`:** drained early defense and fed nearby conquerors (`-1.6 pp` on `48760128853`).
- **Vacating city garrisons for free-upgrade rotation:** left frontier cities open and fed Aztecs (`+0.4 pp`, `VP Share Δ -0.46 pp`, `48763351464`).
