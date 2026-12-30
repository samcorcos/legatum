# Anti-Tyrant Alliances (Failed Wider Policy) and Hard Shared-War Alliance Hold

Date: 2026-12-30  
Issues: [#3937](https://github.com/samcorcos/legatum/issues/3937), [#4081](https://github.com/samcorcos/legatum/issues/4081)  
PR: [#4153](https://github.com/samcorcos/legatum/pull/4153)

## Summary

We tested two approaches on `#3937`:

1. **Failed wider anti-tyrant policy (deleted):** a smooth public threat score, coalition bloc-size discount, wartime alliance bonus, veto relaxations, and war-join / side-war settlement incentives. Under Limited wars (about to become the standard rules in `#4166`), 240 paired held-out games showed no reliable gain in joint attacks against the leader and worse short-gap alliance churn. The entire wider policy was deleted outright.
2. **Kept single-behavior fix (Hard only):** Hard keeps an active Alliance with a useful ally during a shared war instead of breaking it mid-war for local `containment_target` or a lapsed `coalition_target`, while preserving victory, betrayal, insolvency, and Sparta oath exits. On a pre-declared 240-game paired Limited wars audit (`4160001..=4160240`) with a fixed measurement harness, shared-war Alliance breaks fell by 53.4% (`479 -> 223`, `-1.067/g`, 95% CI `[-1.254, -0.887]`), total voluntary breaks fell (`1,278 -> 1,191`, `-0.362/g`), repeat signings fell (`344 -> 301`, `-0.179/g`), and re-signings within 15 turns fell (`82 -> 69`, `-0.054/g`), without hurting attacking teams or initiated damage on the leader. Issue `#3937` remains open because this change reduces mid-war churn rather than increasing how many rivals attack the leader together.

---

## Part 1: Why the Wider Anti-Tyrant Policy Failed (Deleted)

The first two revisions of `#4153` added a public threat score (`tyrant_threat_score`), smooth `runaway_bloc_value` across Peace and War, `coalition_size_discount`, `runaway_join_bonus`, relaxed `conquest_city` / `containment_target` / treasury-runway vetoes, and side-war settlement pulls.

On 240 paired held-out Limited wars games (`4156001..=4156240`, merge base `a0f4ba91e2` vs candidate `8692e48894`, Actions [`52689470717`](https://github.com/samcorcos/legatum/actions/runs/52689470717) vs [`52690464175`](https://github.com/samcorcos/legatum/actions/runs/52690464175)), Limited wars showed no reliable gain in joint pressure:

| Measure (240 paired LW games, `4156001..=4156240`) | Base (`a0f4ba91e2`) | Wider Candidate (`8692e48894`) |
|---|---:|---:|
| Two initially unallied rivals damaged target (all episodes, 20t) | 339/444 (76.4%) | 339/435 (77.9%) |
| First recorded threat per game: two rivals damaged target (20t) | 189/240 | 181/240 |
| First recorded threat per game: mean damage in 20t (captures) | 1,835.6 (111) | 1,829.1 (102) |
| Side wars stopped in 10 turns | 325/398 (81.7%) | 348/430 (80.9%) |
| Same enemies made peace, allied, and both dealt damage | 7/398 | 2/430 |
| Runaway episodes with a new alliance | 151/383 | 95/382 |
| All episodes with a new alliance where both partners dealt damage | 77/444 | 55/435 |
| Repeat signings (re-signings within 15 turns of exit) | 400 (86) | 361 (117) |
| Median observed alliance duration | 23 turns | 40 turns |
| Eliminations | 106 | 90 |

Tracing `BreakTreaty(Security)` across 20 Limited wars games (`130` breaks) showed why alliance churn happened on `origin/master`: `100%` of repeat signings followed a voluntary break, with `55.4%` (`72/130`) triggered by local `containment_target() == Some(with)` (`ThreatTracker` scoring a neighbouring ally as the local top threat even mid-war). Because Limited wars already settles side wars (`settlement.rs`) and triggers coalition pacts (`pact::launch`), the extra threat score, discounts, veto exceptions, and war incentives added complexity and increased `<= 15t` re-signings (`86 -> 117`) without raising joint attacks on the leader.

**Decision:** Delete all threat-score, discount, veto-exception, and war-incentive code outright (no default-off flags) and isolate only the Hard shared-war alliance hold.

---

## Part 2: Fixed Measurement Harness (`crates/sim/examples/coalition_audit.rs`)

Second review (`#4153#issuecomment-8213778518`) identified four flaws in the earlier ad hoc audit script that we fixed in the compact `crates/sim/examples/coalition_audit.rs` harness for future `#3937` evaluation:

1. **Pre-boundary combat turn stamping:** combat occurs before `diplomacy::resolve_boundary` within `resolve_turn`. `coalition_audit.rs` stamps battle and bombardment events with the combat turn before diplomacy resolves and evaluates alliance membership strictly against spans active during combat (`signed <= combat_turn < ended`), never attributing pre-treaty combat to a treaty activated at that turn's boundary.
2. **Initiated attacks separated from retaliation and bombardment:** `Event::Battle` logs `damage_to_defender` as initiated attack damage separately from `damage_to_attacker` (retaliation), and `Event::CityBombarded` logs `population_lost` separately without multiplying by 20 into battle HP.
3. **Frozen eligible set at recognition, split existing vs. new allies:** when a team first becomes a runaway (`coalition::target_state` or `vp_holds`) or crosses 3 Limited wars conquests via a city-ceding settlement (`Event::WarSettled`), the harness freezes living, met, non-allied teams in `pact::reach_percent > 0` along with their peace-truce availability, then counts how many of those frozen teams initiate attacks and their initiated damage over the next 20 combat turns, split into existing allies (allied at recognition) and new allies (allied strictly after recognition).
4. **Exact `#4081` item 4 check:** requires a city-ceding `Event::WarSettled` raising a team's `limited_wars::conquest_points` from `< 3` to `>= 3` with at least two reachable non-allied peaceful neighbours, counting only a new incoming `Event::WarDeclared` (not `WarJoined`) within 5 turns.

---

## Part 3: Single-Behavior Change — Hard Keeps a Useful Shared-War Ally

### Implementation (`crates/ai/src/diplomacy.rs`)

Added two small Hard-only helpers (`useful_shared_war_ally` and `keep_useful_shared_war_ally`, `+54` lines, strictly `PlayerView`-only, zero `crates/core` edits, zero new genes):

- **`useful_shared_war_ally(with)`:** Hard only (`self.difficulty == AiDifficulty::Hard`). True when both our team and `with` are at War with the same living third-party `enemy`, `with` has a non-token public army (`partner_army > 0 && partner_army * 20 >= enemy_army`), and either observed reach (`helper_reach_percent(with, enemy) > 0`) or counted public coalition pact membership (`pact.target == enemy && pact.members.contains(&with)`). Unarmed, `< 5%` token-army, and out-of-reach partners with no pact evidence are never held.
- **`keep_useful_shared_war_ally(with, oath_target)`:** returns true for a useful shared-war ally only when no mandatory exit holds:
  - Victory exits preserved: `progress(v, with) >= ally_progress_limit`, `rival_hold_of(v, with).is_some()`, public `coalition_target(v) == Some(with)`, or `pact.target == with`.
  - Betrayal, insolvency, and oath exits preserved: `v.economy.bankruptcy.is_some()`, `betrayed(v, with, v.team)`, or `oath_target == Some(with)`.
- **Easy, Normal, and peaceful Hard unchanged:** `useful_shared_war_ally` is `false` whenever `difficulty != Hard` or there is no shared war. Verified by integration tests `hard_keeps_useful_shared_war_ally_and_preserves_exits` and `easy_and_normal_keep_alliance_war_opportunity_exit_unchanged` (reviewer test 3: peaceful `alliance_war_opportunity` with an unrelated 8/10 leader keeps the exit on Easy, Normal, and Hard).

### Pre-Declared Paired Limited Wars Audit (`4160001..=4160240`)

Declared in advance on [`#4153#issuecomment-8227540199`](https://github.com/samcorcos/legatum/pull/4153#issuecomment-8227540199) before dispatching. 240 fresh paired 6-player random all-civilizations Hard Limited wars games (`8` shards × `30` games, identical `coalition_audit.rs` blob `d2dd0b7951`):
- **Base:** `origin/master` `405a53551f` + `coalition_audit.rs` (Actions [`52792922116`](https://github.com/samcorcos/legatum/actions/runs/52792922116))
- **Candidate:** `gemini/tyrant-alliances` `cbb43d6dcc` (Actions [`52792929808`](https://github.com/samcorcos/legatum/actions/runs/52792929808))

| Outcome (240 paired LW games, `4160001..=4160240`) | Base (`405a53551f`) | Candidate (`cbb43d6dcc`) | Paired Delta (95% bootstrap CI) |
|---|---:|---:|---:|
| **Primary: breaks during a shared war** | 479 (1.996/g) | **223 (0.929/g)** | **-1.067/g [-1.254, -0.887] (-53.4%)** |
| All voluntary Alliance breaks | 1,278 (5.325/g) | **1,191 (4.963/g)** | **-0.362/g [-0.600, -0.129]** |
| Re-signings within 15 turns of exit | 82 (0.342/g) | 69 (0.287/g) | -0.054/g [-0.121, +0.008] (-15.9%) |
| Flickers within 5 turns of exit | 2 (0.008/g) | 1 (0.004/g) | -0.004/g [-0.017, +0.008] |
| Total repeat signings | 344 (1.433/g) | **301 (1.254/g)** | **-0.179/g [-0.317, -0.033]** |
| Alliances signed / unique pairs per game | 6.883 / 5.450 | 6.533 / 5.279 | -0.350 / -0.171 |
| Alliance duration (median / mean turns) | 25.0 / 40.9 | **30.0 / 44.8** | **+5.0t / +3.9t** |
| Game length / eliminations per game | 290.5 / 0.412 | 291.7 / 0.433 | +1.18 / +0.021 |
| **Guardrail — First threat (`240` vs `239`): `>=2` attackers (20t)** | 172/240 (71.7%) | 170/239 (71.1%) | -0.5 pp [-5.8, +4.5] |
| First threat: initiated attack dmg / ep (`retal_dmg`) | 1,196.7 (180.1) | 1,244.2 (177.0) | +47.6 [-83.4, +182.6] |
| First threat: existing / new allied pair both attacked | 37.5% / 19.6% | 36.4% / 17.2% | -1.1 pp / -2.4 pp |
| **Guardrail — All episodes (`456` vs `472`): `>=2` attackers (20t)** | 338/456 (74.1%) | 351/472 (74.4%) | +0.2 pp [-3.7, +4.3] |
| All episodes: initiated attack dmg / ep (existing / new ally dmg) | 1,283.2 (469.5 / 189.1) | 1,329.5 (491.4 / 182.3) | +46.3 [-58.4, +152.2] |
| Complete 20t windows (`354` vs `361`): `>=2` attackers / dmg | 76.3% / 1,311.9 | 74.5% / 1,368.6 | -1.8 pp / +56.7 |
| 3-conquest settlements (`65` vs `73`): `>=1` / `>=2` attackers / dmg | 83.1% / 63.1% / 879.2 | **91.8%** / 65.8% / 913.6 | **+8.7 pp [+2.3, +16.3]** / +2.7 pp / +34.4 |
| `#4081` item 4 (exact settlement + incoming `WarDeclared` `<=5t`) | 23/48 (47.9%) | 22/59 (37.3%) | -10.6 pp (small sample, no gain) |

### Verification & Public Human Gate (`d41b4e0143` vs `f82c7b630`)

- **Tests & lint:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `rust-test (ai-tests)` (including `hard_keeps_useful_shared_war_ally_and_preserves_exits` and reviewer test 3 `easy_and_normal_keep_alliance_war_opportunity_exit_unchanged`), and `tools/gates/check.py` (`hygiene`, `public-claims`, `commit-identity`, `engine-invariants`) all pass.
- **Pins (`tools/sim/repin.sh` on integrated `d41b4e0143` after `#4329` fixed `#4317`, refreshed after merging `#4281` / `6edc0e0f20`):** Easy and Normal `default_ai_tapes` (`[1899377210065595692, 9078945292085947626, 6266713990241058654]`) and all `12/12` `determinism` fixtures are unchanged. Only Hard's `scripted_hard_city_fire_tape` updated (`10132161190328596417 -> 5432159309295656718` vs `6edc0e0f20`; previously `4154085566378344336 -> 5150287925573137093` vs `d41b4e0143`) because Hard diplomacy intentionally holds useful shared-war allies.
- **Public human gate (`tools/sim/human_bench.py run --mode all`, paired `master-d41b4e014` vs `cand-f82c7b630`, `3/3` parts, `Split: all`, `Smoke: no`):** **`Gate: PASS`**
  - **Proxy (`16/16`, 6p random full roster, seeds `1..16`, `0/0` panics, `0/0` stalls/draws):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0/-0`, `p = 1.0000`), Proxy win rate `0/16 -> 0/16`, Proxy survival `4/16 (25.0%) -> 5/16 (31.2%)` (`+6.2 pp`), median Hard win `T269.5 -> T265.5`.
  - **Checkpoints (`14/14`, `224` runs):** pooled `128/224 (57.1%) -> 128/224 (57.1%)` (`+0/-0`, `p = 1.0000`; `held_out 32/48 -> 32/48`, `defense 100.0% -> 100.0%`, `war-india-sparta-t142 +38.1` score).
  - **Replay (`4` games, `256` pooled runs):** `0` regressions (`pooled all`: `hybrid conquest 0.0 -> 0.0`, `hybrid counter 37.9 -> 37.9`, `race cities 4.3 -> 4.2`, `storm conquest 62.1 -> 62.1`, `storm counter 32.8 -> 33.2 [+0.4]`; `held_out rome-3`: `hybrid conquest 0.0 -> 0.0`, `hybrid counter 4.7 -> 4.7`, `storm conquest 96.9 -> 96.9`, `storm counter 23.4 -> 23.4`, `race cities 5.7 -> 5.7`).

## What Remains Open

Issue [#3937](https://github.com/samcorcos/legatum/issues/3937) remains open. This change stops Hard from breaking useful shared-war alliances mid-war, cutting shared-war breaks by 53.4% and repeat signings by 12.5%, without hurting attacks on the leader. It does not yet increase how many rivals attack a leader or conqueror together under Limited wars.

