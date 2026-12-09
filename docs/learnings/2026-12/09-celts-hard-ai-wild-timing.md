# Hard Celts: wiring SearchBrain `goal_action_context` and strict closer `CallTheWild` timing (2026-12-09)

## Diagnosis

In the Rules 124 1,056-game all-faction census (`e8341f6f`, seeds `1810001..1811056`), Hard Celts won `81/768 (10.55%)` despite `73.2%` survival — `WR|Alive` was only `14.4%` (#9 of 11). Replaying losing Celts seed `1410267` exposed two interacting root causes in shipped Hard (`SearchBrain::new(ScriptedBrain::with_difficulty(..., Hard), SearchConfig::experimental_full())`):

1. **Silent bypass of `celts_playbook = 2` in `SearchBrain` and `OpeningBrain`:** `SearchBrain::goal_action_context()` (`crates/ai/src/search/mod.rs`) and `OpeningBrain::goal_action_context()` (`crates/ai/src/openings.rs`) hardcoded `Faction::Aztecs` and returned `(DecisionParams::default(), false)` for every other faction. That stripped Hard Celts' `celts_playbook = 2` on `CallTheWild`, falling through to the legacy non-playbook check (`(w.sites.len() as i32) < w.cities`) which permanently refused re-calls whenever `with_camp >= 1` (after a single new city or cleared camp). On 528-game screening (`1410001..1410528`), 10+-city Celts completed Raise the Warbands in only `9/53 (17.0%)` games.
2. **Premature T210 / 7-of-10 VP `CallTheWild` dogpiles:** Restoring `celts_playbook = 2` alone lifted 10+-city goal completion from `17.0%` to `100.0%` (`+1.0 pp`, `+19/-15` flips on screening), but 14 of the 15 flipped losses called the Wild early at `celts_wild_late = 70` (T210 on Rules 124's ~290-turn games) or with `WILD_PLAYBOOK_SLACK = 1` (7/10 VP), spawning 6-Gold-upkeep camps and triggering coalition + `wild_camp_denial` dogpiles before Celts could start a winning VP hold.

## Fix & Net-Negative Code Budget

- Wired `Faction::Celts` through `SearchBrain::goal_action_context()` and `OpeningBrain::goal_action_context()`, reading `decisions_for_difficulty` so Hard Celts sees `celts_playbook = 2` and `celts_wild_late = 95`.
- Made Hard `wild_window` in `crates/ai/src/goal_actions.rs` a strict closer (`slack = 0` when `hard == true`, requiring the +2 VP to reach `s.target` with time to hold, and setting `(Faction::Celts, "celts_wild_late", 95)` in `BUILTIN_HARD_FACTION_DECISIONS`).
- Retired permanently-off Nov-2026 `celts_playbook` bits 1 (`LIGHT_GARRISONS`: `sheltered_city`, `garrisoned_city_count`) and 4 (`SOFT_TARGETS`: `celtic_soft_target`) while keeping the `0..=7` gene range intact, yielding `-98` net lines in `crates/ai/` (`103 insertions, 201 deletions`) in compliance with `#1160`.
- Added unit test `shipped_search_brain_applies_hard_celts_wild_recall_and_closer_timing` in `crates/ai/src/goal_actions.rs`.

## Verification

- **Untouched 1,056-game held-out (basis for measured gain; `ai-bench.yml`, run `48243985341`, candidate `72025c45` vs pinned `master e8341f6f`, seeds `1810001..1811056`, 768 seats/faction, 0 panics):**
  - Celts: **`81/768 (10.55% [8.6, 12.9]) -> 115/768 (14.97% [12.6, 17.7])`**, **`+4.43 pp`**, flips **`+48/-14`**, exact two-sided McNemar **`p = 1.74e-05`**, `WR|Alive` `14.4% -> 20.7% (+6.3 pp)`, Avg VP `4.73 -> 4.91`, VP Share Δ **`+0.46 pp`**.
  - Surgical isolation: **`0/288` diffs** in non-Celts lobbies (excluding wall-clock timing).
  - Best / Worst WR ratio across all 11 factions narrowed from `18.75% / 5.60% = 3.35x` to `17.71% / 5.73% = 3.09x`.
- **Historical pre-rebase screening (`ai-bench.yml`, run `48238114073`, `21633625` vs `c4affab7`, seeds `1410001..1410528`, 528 games, 384 Celts seats, 0 panics):** Celts `45/384 (11.7%) -> 65/384 (16.9%, +5.2 pp, flips +25/-5, McNemar p = 0.0002, VP Share Δ +0.17 pp)`.
- **Public 3-part human-play gate (`tools/sim/human_bench.py`, `72025c45` vs `e8341f6f`):**
  - Checkpoints (`12` scenarios / `192` paired runs): `64/192 (33.3%) -> 64/192 (33.3%), +0.0 pp (+0/-0, Δ Score +0.0)`.
  - Recorded human games (`3` games / `192` salts per mode): `+0.0` diff across all metrics (`hybrid`, `storm`, `race`).
  - Proxy v7 (`16` paired games): Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%, +0.0 pp, +0/-0, p = 1.0000)`, Proxy survival `3/16 -> 3/16`, median win turn `T283.5 -> T283.5`, `0` panics.
  - Overall verdict: **`Gate: PASS`**.
- **Determinism & Easy/Normal pins:** `cargo test --release -p legatum-sim --test determinism` (`12/12` passed); only the Hard-only `scripted_hard_city_fire_tape` pin moved (`2367882484032625032 -> 6475193620992133540`), Easy/Normal `default_ai_tapes` byte-identical.

## Lesson

Any `ScriptedBrain`-level faction behavior routed through `goal_actions` (including `CallTheWild`) is silently skipped by shipped Hard unless `SearchBrain::goal_action_context()` and `OpeningBrain::goal_action_context()` forward that faction's decisions. Always verify shipped `SearchBrain` end-to-end when diagnosing faction goal underperformance.
