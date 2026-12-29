# Coalition Coherence, Order-Collision Protection, and Quiet/Leader Peace Tribute Fixes (#3937, PR #4101)

**Date:** 2026-12-29
**Scope:** AI-only (`crates/ai/src/{runaway,diplomacy,deals,plan,scripted,search/win_plan}.rs`), zero `crates/core` changes, zero `RULES_VERSION` bump.

## Root Causes Found in Round 0 Chronicles & Peer Review

1. **Coalition truce ping-pong (`26` next-turn coalition exits across 6 games):**
   - `runaway.rs::coalition_pledge` pledged to `v.diplomacy.pact` whenever `pact.join_blocked.is_none()`, ignoring active Peace truces (`DeclareWar { breach: false }` blocked in `v.diplomacy.actions`). On a launched pact, `pact::resolve` added the member at turn `T`, `pact::launch` could not declare War at `T+1`, and `drop_lapsed` immediately ejected it at `T+1`.
   - **Follow-up catch (Claude Opus 5.6 review):** `search/win_plan.rs::refine_diplomacy` runs *after* `plan_diplomacy` and can flip a declined Peace offer from a 3-VP leader (below the near-victory exemption) into Accept while leaving `Order::Coalition { join: true }` in the same turn's orders. Core applies Peace first (creating a 10-turn truce) and then inserts the coalition pledge, reproducing the exact join-then-drop-out bug. Stripping same-turn `Order::Coalition { against, join: true }` for any team whose Peace is accepted at the end of `refine_diplomacy` guarantees the two orders never coexist on final `refine_turn` output.

2. **Coalition order-collision hijack (`#4088`):**
   - Core's `pact::launch` skips injecting a standing member's automatic `DeclareWar` whenever *any* of that member's own diplomatic orders names `pact.target` — including a routine `RespondToProposal { accept: false }` declining a leader's Open Borders or Trade offer.
   - `diplomacy.rs::plan_diplomacy` now computes `coalition_launch_target` across all four public launch conditions (`pact.launched.is_some()`, `rival_hold_of`, `strength_launch`, and `Attacked` via `defender_in(r, member)` on any pact member at War with `pact.target`), skipping proposals from `pact.target` in `prepare_and_answer_incoming`, withholding peaceful offers/breaks to it, and retaining `!non_war_names_target` before committing orders.

3. **Bloodless & leader Peace tribute (`9` zero-damage paid peaces / `358g` in 6 games) + Pillar 5 fog-of-war lesson:**
   - Losing AIs were paying Gold/GPT for Peace to the public coalition target (`pact.target`) and across completely unfought wars; meanwhile winning AIs demanded `tribute(other)` on quiet fronts, returning `-100` on 0-Gold Peace and deadlocking quiet wars.
   - **Pillar 5 review lesson:** an initial draft of `quiet_war_front` checked own military units within `5` tiles of rival cities. Because `CITY_SIGHT` is `3` (and LOS can be blocked by Mountains/Forests/Hills), a rival querying free `"What would it take?"` Peace quotes could detect an unseen AI army 4–5 tiles from its city (`0g -> 63g`), and a quiet `0g` quote could break (`-100`) the very next turn if our own unit stepped forward.
   - **Fix & `created_turn == turn` timing lesson:** restrict the `ours_seen_by_them` half strictly to own military (non-Scout) units inside the rival's owned territory or within unobstructed `CITY_SIGHT` (`3`) of its known cities (using only our explored terrain via `los::blocker`). Crucially, core's `diplomacy::resolve_boundary` sets `PeaceProposal::created_turn = effective_turn` (`submit_turn + 1`), so a real proposal submitted on Turn `T` arrives on Turn `T+1` with **`created_turn == v.turn`** (not `created_turn + 1 == v.turn`). Relying on `created_turn + 1 == v.turn` and `remembered_threats` missed live proposals on arrival AND failed whenever an enemy unit stepped back while still visible (since `remembered_threats` excludes visible units). Persisting both quiet and active states from the turn before arrival in `PlanMemory::front_states: BTreeMap<TeamId, (u32, bool)>` (populated in `finish_logged` via `note_front_states()` before `note_war_fights`) and checking `known_proposer.is_some() && (created_turn == v.turn || created_turn + 1 == v.turn)` with `recorded_turn + 1 == v.turn` cleanly honors both directions on arrival without changing live same-turn `suggest_deal_gold` probes (`known_proposer == None`): a quiet `0 Gold` quote waives winning tribute even if our own unit steps into rival `CITY_SIGHT`, and an active losing quote still accepts even if the enemy unit steps back or leaves sight.
   - `refuses_pact_target_tribute` blocks paying Gold/GPT to `pact.target` (including an empty pact shown for any clear public leader) unless an own city is genuinely about to fall to `pact.target` (`city_falling_to`, unaffected by third-party sieges).

## Verification & Benchmark Evidence

All benchmarks below were measured on the final code head `6cbdceddc` (zero `crates/core` changes; zero `RULES_VERSION` bump) against its exact merge base `3b87b0c63` (which includes `#4076`).

### 1. Apples-to-apples 6-game paired chronicle (`seeds 2100001..2100006`, 6p Hard `--random-all-factions`, Deals + Industry + Missions)

| Metric | Merge base (`3b87b0c63`) | Candidate (`6cbdceddc`) | Delta |
|---|---:|---:|---:|
| `next_turn_coalition_exits` | `26` (`11/4/4/6/1/0`) | **`0`** (`0/0/0/0/0/0`) | **`-26` (`-100%`)** |
| `zero_dmg_paid_peaces` | `9` (`358g`) | **`1` (`31g`)** | **`-8` (`-327g`)** |
| Peace clear rate | `124/338` (`36.7%`) | **`162/407` (`39.8%`)** | **`+3.1 pp`** |
| `joint_wars_secondary_helped` | `28/38` (`73.7%`) | **`36/41` (`87.8%`)** | **`+14.1 pp`** |
| `alliance_flickers_le5t` | `2` | **`1`** | **`-1`** |
| VP holds broken | `0/6` (`0.0%`) | `1/7` (`14.3%`) | `+14.3 pp` |
| Panics / hash mismatches | `0 / 0` | `0 / 0` | `+0` |

_(The single remaining `zero_dmg_paid_peace` is seed `2100006` Turn 153, where an active Knight stood 3 tiles from a Swiss city — genuinely non-quiet.)_

### 2. Paired `human_bench.py run --mode all` (`3b87b0c63` vs `6cbdceddc`, 3/3 parts)

- **Gate: `PASS`** (`0/0` panics across all 3 parts).
- **Proxy-vs-Hard (`16/16`, seeds `1..16`, 6p `--random-all-factions`):** Hard stop `16/16 (100.0%) -> 16/16 (100.0%)` (`+0/-0`, McNemar `p = 1.0000`), Proxy win `0/16 -> 0/16`, Proxy survival `37.5% -> 31.2%` (`-6.2 pp`), median Hard win `T247 -> T248.5`.
- **Checkpoints (`14` checkpoints, `224` runs):** `118/224 (52.7%) -> 118/224 (52.7%)` (`+0/-0`, `p = 1.0000`; `held_out` `32/48` `66.7%`, `train` `86/176` `48.9%`).
- **Replay (`4` games × `64` runs/mode = `256` pooled):** `held_out` `+0.0` on all 5 rows; `all` `hybrid counter` `39.1% -> 38.7%` (`-0.4`, `-1.4..+0.6`), all other rows `+0.0`.

### 3. Mixed-table 1,200-seed (2,400-game) Half-Roster Swap H2H on GitHub Actions (`ai-bench.yml`)

- **Runs:** Batch 1 [`52610898116`](https://github.com/samcorcos/legatum/actions/runs/52610898116) (`seeds 2210001..2210600`, `600/600` games, `0` panics) + Batch 2 [`52611901397`](https://github.com/samcorcos/legatum/actions/runs/52611901397) (`seeds 2210601..2211200`, `600/600` games, `0` panics).
- **Swapped commits (Hard-only toggle on `6cbdceddc`):** Half A ON (`568b96df30`: Switzerland, India, Byzantium, Germany, Celts, Mongols, Sparta) vs Half B ON (`37aa8aafea`: Athens, Aztecs, Egypt, Rome, Russia, Inca).
- **Pooled result (`1,200` paired seeds / `7,200` paired seats per arm):**
  - ON wins `1,184/7,200` (`16.44%/seat`) vs OFF wins `1,216/7,200` (`16.89%/seat`).
  - **Paired seed-level delta:** **`-0.444 pp/seat`** (`SE = 0.460`, **95% CI `[-1.346, +0.457] pp/seat`**) — **Gate (`> -1.50 pp/seat` 95% CI lower bound): `PASS`**.
  - Seed-level flips ON>OFF vs OFF>ON: `+129 / -145` (two-sided McNemar `p = 0.3649`); Mean VP/seat `6.264 -> 6.240` (`-0.024`); Eliminations `1,015 -> 1,015` (`+0`); `4/13` factions `>= 0 pp` (India `+2.14 pp`, Russia `+1.30 pp`, Germany `+0.18 pp`, Mongols `+0.18 pp`; largest dips Byzantium `-2.62 pp`, Switzerland `-2.23 pp`, none significant).
