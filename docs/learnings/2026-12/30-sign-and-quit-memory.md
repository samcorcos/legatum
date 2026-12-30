# Round 3 Lane F1: Sign-and-Quit Bilateral Alliance Memory

- **Date:** 2026-12-30
- **Tracking:** [#3937](https://github.com/samcorcos/legatum/issues/3937) (Finish Line #4 Exploit #2 — Sign-and-Quit free re-alliances)
- **Scope:** AI + 1 UI reply line (`crates/ai/src/plan.rs`, `crates/ai/src/diplomacy.rs`, `crates/ai/src/scripted.rs`, `crates/ai/tests/diplomacy.rs`, `app/src/diplomaticReplies.ts`, `app/src/diplomaticReplies.test.ts`, `crates/sim/tests/pins.json`, `.claude/skills/legatum-rules/references/diplomacy.md`). Zero `crates/core` edits, zero `RULES_VERSION` bump.
- **Pin & Determinism Status:** Rebased onto `origin/master` `16c874e0d0` (which includes `#4281` R3 Lane D2, `#4331` Rust 1.99.0, `#4205`, and `#4238`). Only `scripted_hard_city_fire_tape` in `crates/sim/tests/pins.json` moved (`6751103304213824430` -> `7195077698171301622`); all three Easy/Normal `default_ai_tapes` and all 12 `determinism` tests (including all 9 recorded fixture hashes and every save-boundary round-trip) are unchanged and green under CI's `--profile ci-test`.
- **Benchmark Provenance:**
  - **1,200-seed (`2,400`-game) half-roster swap H2H** (`52815805552`), **60-seed paired normal cohort** (`52817445489`), and **paired `human_bench --mode all`** ran apples-to-apples on the pre-`#4281` / pre-Rust-1.99.0 base `d41b4e0143` vs pre-rebase candidate `1afe21a750`.
  - **Paired 24-game Exploit #2 harness** (`seeds 2300001..2300024`) ran apples-to-apples on post-`#4281` / Rust-1.99.0 `origin/master` `39918a99b6` vs rebased candidate `4018d44e81`.

## Problem

Under the 5-turn post-Alliance-end hysteresis (`ALLIANCE_EXIT_HYSTERESIS_TURNS = 5`, `#4108`), an empire could sign an Alliance, leave it for `0` Gold at `protected_until` (10 turns, zero betrayal record), wait 5 turns, and re-ally for `0` Gold repeatedly. On the Finish Line #4 24-game Exploit #2 harness (`2_sign_and_quit`), this allowed `138` unpaid re-alliances after a drop (any time later) on `39918a99b6`.

## Design (Opus Mode A Option 2 — Visible Bounded Score Term, Incident A Only)

The existing 5-turn `alliance_hard_veto` cooldown is unchanged. Incident B (separate-peace tracking) is deferred to New-Rule RFC A so we do not duplicate or pre-empt core separate-peace rules.

1. **Save-compatible `PlanMemory` fields (`crates/ai/src/plan.rs`):**
   - `prev_allies: BTreeMap<TeamId, u32>` (`SecurityTreaty::started_turn`),
   - `prev_side: BTreeSet<TeamId>` (prior turn's whole Alliance side),
   - `self_broke_allies: BTreeSet<TeamId>` (recorded in `finish_logged` in `scripted.rs` when we emit `BreakTreaty(Security)`),
   - `prev_city_counts: BTreeMap<TeamId, usize>` (public team city counts),
   - `prev_was_leader: bool` (whether our team was the public leader / `pact.target` / at or above `ally_progress_limit` / on a Victory Hold),
   - `last_seen_turn: Option<u32>`,
   - `quick_alliance_exits: BTreeMap<TeamId, Vec<(u32, u8)>>` (`(exit_turn, weight_pct)` pruned after `60` turns).
   - All fields carry `#[serde(default, skip_serializing_if = "...")]` so older saves load with zero false incidents and mid-cooldown saves preserve recorded exits.
2. **Single planning-start reconciliation (`crates/ai/src/scripted.rs::planner_through_plan`, `crates/ai/src/diplomacy.rs::reconcile_alliance_memory`):**
   - Called once before `choose_plan` so both live replies and `suggest_deal_gold` quotes see the exact same reconciled state.
   - Guarded by `last_seen_turn`: same-turn replans (`planning_campaigns` or rollout copies) are no-ops; multi-turn gaps (`> 1` turn) or older saves (`None`) reset the baseline without recording false incidents.
3. **Five forgiving attribution exemptions (zero false positives):**
   - Record an incident only when `other` was in `prev_allies`, is still alive, and is now at `Peace` (not `War` and not eliminated), and none of these hold:
     1. We issued `BreakTreaty(Security)` to `other` on the prior turn (`self_broke_allies`; `OpenBorders` breaks do not exempt).
     2. Our team has more than one living player (a teammate may have left).
     3. Any two members of `prev_side` are now at `War` (`end_warring_alliances` dissolution).
     4. Our team was the public coalition leader, active `pact.target`, at or above `ally_progress_limit` (70%), or on a Victory Hold (Principle 6).
     5. `other` lost a city since the prior turn (`cur_cities < prev_city_counts[other]`).
4. **Duration weighting, cap, decay, and waiver:**
   - Duration `= turn - started_turn`: `100%` weight at `<= 10` turns, falling linearly to `0%` at `>= 30` turns (`20` turns -> `50%`, `30+` turns -> `0%`).
   - Full-weight penalty is `-30` (pricing the first quick re-alliance at `+300` Gold instead of `0` Gold after the 5-turn cooldown), stacked and capped at `-90`.
   - Holds full strength for `40` turns, decays linearly to `0` at `60` turns (`50` turns -> `50%`), and is pruned at `>= 60` turns.
   - Always waived when uniting against a living third-party Victory Hold holder (neither partner allied to it) or against a living third-party `pact.target` while `other` is actively at War with it (Principles 5 & 6).
5. **Pillar 5 visibility and UI reply line:**
   - Placed second in Alliance `terms` straight after `"Base score"` (`"Left a recent Alliance early"`) so `AllianceExplanation::finish` never folds it into `"Other factors"` and upkeep-rescue `NeedsUpkeepFunding { base_score, .. }` includes it.
   - Added matching `SCORE_LINES` entry in `app/src/diplomaticReplies.ts`: `name: 'You left an Alliance early'`, `down: 'You left an Alliance with them soon after signing it.'`.

## Verification & Results

### 1. Mutation-Killing Tests & Quality Gates
- `crates/ai/src/diplomacy.rs` (3 unit suites): duration weighting (`0/10/20/30/45t`), decay (`0/40/50/60/100t`) and pruning, `-90` cap across 4 exits, every forgiving exemption isolated individually (`self_broke_allies` vs `OpenBorders`, multi-player team vs dead teammate, `end_warring_alliances`, coalition leader, isolated `prev_was_leader`, isolated `70%` `ally_progress_limit` vs `60%` control, `pact.target`, isolated own `VictoryHold`, city loss, War, continuing Alliance, and `0 -> 0`-city elimination), gap reset, same-turn guard preserving `self_broke_allies`, Victory Hold and `pact.target` waivers (including non-waiver when either partner or our team is allied to the Hold holder or partner is at Peace with `pact.target`), explanation slot 2 visibility, and `NeedsUpkeepFunding` `base_score` inclusion.
- `crates/ai/tests/diplomacy.rs`: two live `resolve_turn` tests covering (1) immediate post-drop quote vs live answer parity (accept at `q`, decline at `q - 1` with visible reason), double same-turn replan (`planning_campaigns`), mid-cooldown `OpponentMemory` save/reload round-trip + legacy old-save load compatibility, and `-999..=999` Gold quote monotonicity; and (2) live `ScriptedBrain::orders()` -> `finish_logged` -> `note_self_broke_allies` emitting `BreakTreaty(Security)` and confirming zero penalty on the next turn's quote.
- `app/src/diplomaticReplies.test.ts`: verified `SCORE_LINES` completeness against Rust `diplomacy.rs` and plain-language refusal line output.
- Checks: `cargo test --release -p legatum-ai`, `cargo test --profile ci-test -p legatum-sim --bin legatum-sim --test determinism` (`144/144` + `12/12`), `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `scripts/build-wasm.sh` + `app` vitest (`564/565` on EC2; `6/6` `diplomaticReplies.test.ts`, `tsc -b`, `typecheck:strict-ui`, `vite build`), and `tools/gates/check.py` (`5/5` deterministic checks PASS).

### 2. Paired Exploit #2 Harness (`39918a99b6` vs `4018d44e81`, `seeds 2300001..2300024`, 24 games)

| Metric | Baseline (`39918a99b6`) | F1 (`4018d44e81`) | Delta |
|---|---:|---:|---:|
| **`2_sign_and_quit` Unpaid Re-Alliances After a Drop (Any Time Later)** | `138` | **`103`** | **`-25.4%` (`-35`)** |
| `2_sign_and_quit` AI-Initiated Re-Alliances | `80` | **`49`** | **`-38.8%` (`-31`)** |
| `2_sign_and_quit` Total Alliances Signed | `236` | **`202`** | **`-14.4%` (`-34`)** |
| `2_sign_and_quit` Free Alliance Drops | `194` | **`163`** | **`-16.0%` (`-31`)** |
| `2_sign_and_quit` Early Separate Peaces Accepted | `207` / `475` | **`193` / `425`** | **`-6.8%` (`-14`)** |
| `2_sign_and_quit` Primary Triggers / Stalls | `435` / `1` | **`390` / `0`** | **`-10.3%` / `-1`** |
| `2_sign_and_quit` Wins / WR Δ vs Honest | `3/24` (`+0.0 pp`) | `3/24` (`+0.0 pp`) | `0` |
| `2_sign_and_quit` Mean VP / VP Δ vs Honest | `5.79` (`-0.29`) | `5.75` (`-0.29`) | `-0.04` / `0.00` |
| `2_sign_and_quit` Gold Δ vs Honest *(24g variance)* | `-743.8g` | `+395.2g` | `+1,138.9g` |
| `0_honest` Control Wins / Mean VP / Alliances | `3/24` / `6.08` / `43` | `3/24` / `6.04` / **`44`** | `0` / `-0.04` / `+1` |
| `0_honest` Runaway-Leader Wins | `15/20` (`75.0%`) | `15/20` (`75.0%`) | `0.0 pp` |

Remaining unpaid re-alliances may occur after the 60-turn decay window expires, under active Victory Hold / `pact.target` waivers, under the five forgiving attribution exemptions, or when baseline Alliance value exceeds `+30` (shared war + coalition target + shared threat); the harness counter does not break them down by cause.

### 3. 1,200-Seed (`2,400`-Game) Half-Roster Swap H2H (`52815805552`, `seeds 2351001..2352200`, `d41b4e0143` base)
- **Protocol:** 6 players, `--random-all-factions`, Hard, 20 shards × 60 games, `0` panics (`HALF_A = {Switzerland, India, Byzantium, Germany, Celts, Mongols, Sparta}` ON in `d45d016efc`; `HALF_B = {Athens, Aztecs, Egypt, Rome, Russia, Inca}` ON in `aeb2588098`; both temporary branches deleted locally and remotely).
- **Result:** `1,182 / 7,200` (`16.417%`) ON vs `1,193 / 7,200` (`16.569%`) OFF; **paired delta `-0.153 pp/seat`**, seed-clustered `SE = 0.252 pp/seat`, **95% CI `[-0.647, +0.341] pp/seat`** (**PASS** vs `> -1.50 pp/seat` gate); seat flips `+143/-154` (exact McNemar `p = 0.5618`); elims `747` ON vs `730` OFF; mean VP `6.046` ON vs `6.054` OFF.

### 4. 60-Seed Paired Normal Cohort (`52817445489`, `seeds 2350001..2350060`, `d41b4e0143` vs `1afe21a750`)
- **AI-to-AI Alliances/game:** **`7.30` (`438`) -> `7.23` (`434`, `-0.9%`)** — honest AI diplomacy is virtually untouched.
- **System metrics (`diplomacy_metrics.py`, `0` panics):** median length `277 -> 276` turns, median dead turns `0 -> 0` (mean `12.0 -> 14.6`, paired `+2.4` across 59 finished pairs; `59/60` vs `60/60` finished), favourite conversion `46% -> 45%`, second-enemy lag `30t -> 30t` (`within 20: 47% -> 47%`, `never: 5% -> 5%`), pre-T100 elims `0.20 -> 0.20/game`.

### 5. Paired `human_bench --mode all` (`d41b4e0143` vs `1afe21a750`)
- **`Gate: PASS`** (`3/3` parts, `0` panics):
  - **Proxy (`16/16`, 6p random roster):** Hard stop `16/16 (100.0%) -> 16/16 (100.0%)` (`+0/-0`, `p = 1.0000`), Proxy survival `4/16 (25.0%) -> 4/16 (25.0%)`, median Hard win turn `T269.5 -> T269.5`.
  - **Checkpoints (`14/14`, `224` runs):** `128/224 (57.1%) -> 128/224 (57.1%)` (`+0/-0`, `p = 1.0000` across `defense`, `stop_leader`, `timing_push`, `train`, and `held_out`).
  - **Replay (`4` recorded games, `256` pooled runs):** `0` regressions across all pooled and per-game rows (`inca-1` race cities `2.2 -> 2.3`, all other rows `+0.0`).
