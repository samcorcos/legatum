# Anti-Tyrant Alliances (Failed Wider Policy) and Hard Shared-War Alliance Hold

Date: 2026-12-30  
Issues: [#3937](https://github.com/samcorcos/legatum/issues/3937), [#4081](https://github.com/samcorcos/legatum/issues/4081)  
PR: [#4153](https://github.com/samcorcos/legatum/pull/4153)

## Summary

We tested two approaches on `#3937`:

1. **Failed wider anti-tyrant policy (deleted):** a smooth public threat score, coalition bloc-size discount, wartime alliance bonus, veto relaxations, and war-join / side-war settlement incentives. Under Limited wars, 240 paired held-out games showed no reliable gain in joint attacks against the leader and worse short-gap alliance churn. The entire wider policy was deleted outright.
2. **Kept single-behavior fix (Hard only):** Hard keeps an active free-exit Alliance with a useful ally during a shared war instead of breaking it mid-war for local `containment_target` or a lapsed `coalition_target`, while preserving victory, betrayal, insolvency, and Sparta oath exits. A partner counts as useful only with a non-token public army (`>= 5%` of the shared enemy's army) and observed reach (`helper_reach_percent > 0`); a pact-membership bypass from the prior revision was removed after peer review showed a distant pact member contributes zero reach-weighted army. On a pre-declared 240-game paired Limited wars run prior to `#4281` and the pact-bypass removal (`4160001..=4160240`, [historical audit source `cbb43d6dcc`](https://github.com/samcorcos/legatum/blob/cbb43d6dcc0572559a2ce2578a16e01d1c5bf8f3/crates/sim/examples/coalition_audit.rs)), voluntary Alliance breaks during an active shared war fell by 53.4% (`479 -> 223`, `-1.067/g`, 95% CI `[-1.254, -0.887]`). Final integrated `human_bench.py --mode all` and paired benchmarks (`diplomacy_metrics.py`, mixed-table H2H strength, and post-fix breakup counts) are deferred until `#4169` (Limited wars standard) lands on `master`. Issue `#3937` remains open because this change reduces mid-war exits rather than increasing how many rivals attack the leader together.

---

## Part 1: Why the Wider Anti-Tyrant Policy Failed (Deleted)

The first two revisions of `#4153` added a public threat score (`tyrant_threat_score`), smooth `runaway_bloc_value` across Peace and War, `coalition_size_discount`, `runaway_join_bonus`, relaxed `conquest_city` / `containment_target` / treasury-runway vetoes, and side-war settlement pulls.

On 240 paired held-out Limited wars games (`4156001..=4156240`, merge base `a0f4ba91e2` vs wider candidate `8692e48894`, Actions [`52689470717`](https://github.com/samcorcos/legatum/actions/runs/52689470717) vs [`52690464175`](https://github.com/samcorcos/legatum/actions/runs/52690464175)), the wider policy showed no reliable gain in joint pressure under Limited wars and increased short-gap re-signings (`86 -> 117` within 15 turns; repeat signings `400 -> 361`; eliminations `106 -> 90`; historical ad hoc audit figures showed two unallied rivals damaging the target `339/444` vs `339/435`, first-threat mean damage `1,835.6` vs `1,829.1`, and former enemies making peace, allying, and both dealing damage `7/398` vs `2/430`).

Tracing `BreakTreaty(Security)` across 20 Limited wars games on an experimental build that also included the `tyrant_alliance_lapsed` exit (`130` breaks; not clean `master`) showed that repeat signings followed voluntary mid-war breaks, with `72/130` (`55.4%`) triggered by `containment_target() == Some(with)`. Because Limited wars already settles side wars (`settlement.rs`) and launches coalition pacts (`pact::launch`), the extra threat score, discounts, veto exceptions, and war incentives added complexity without increasing joint attacks on the leader.

**Decision:** Delete all threat-score, discount, veto-exception, and war-incentive code outright (no default-off flags) and isolate only the Hard shared-war alliance hold.

---

## Part 2: Audit Harness Removed and Faulty Measures Withdrawn

The ad hoc `crates/sim/examples/coalition_audit.rs` example (archived at [`cbb43d6dcc`](https://github.com/samcorcos/legatum/blob/cbb43d6dcc0572559a2ce2578a16e01d1c5bf8f3/crates/sim/examples/coalition_audit.rs)) was removed from PR `#4153`. Peer review identified faults in its attack, settlement, and truce tracking:

1. **Automatic city fire counted as initiated attacks:** any positive `Battle.damage_to_defender` was counted, so automatic defensive city fire (`Attacker::City`) made a passive city count as an attacker.
2. **Pair attribution and overlap:** new allied pairs were not keyed by `(pair, signing_turn)` and existing/new ally damage could overlap within an episode.
3. **`#4081` settlement proxy and truce checks:** any city-ceding settlement on the map could enable an unrelated team's 3-conquest crossing instead of checking `ceded[].to`, and truce checks tested `effective_turn` instead of `Peace` + `turn >= guarantee_until`.

All attacker, initiated-damage, joint-pair, `#4081` settlement-crossing, and truce figures from that harness are withdrawn.

---

## Part 3: Single-Behavior Change — Hard Keeps a Useful Shared-War Ally

### Implementation (`crates/ai/src/diplomacy.rs`)

Added two small Hard-only helpers (`useful_shared_war_ally` and `keep_useful_shared_war_ally`, `+45` lines, strictly `PlayerView`-only, zero `crates/core` edits, zero new genes):

- **`useful_shared_war_ally(with)`:** Hard only (`self.difficulty == AiDifficulty::Hard`). True when both our team and `with` are at War with the same living third-party `enemy`, `with` has a non-token public army (`partner_army > 0 && partner_army * 20 >= enemy_army`), and observed reach (`helper_reach_percent(with, enemy) > 0`, within 16 hexes). Unarmed, `< 5%` token-army, and distant (`>= 16` hexes) partners — including distant launched coalition-pact members — are never held.
- **`keep_useful_shared_war_ally(with, oath_target)`:** returns true for a useful shared-war ally only when no mandatory exit holds:
  - Victory exits preserved: `progress(v, with) >= ally_progress_limit`, `rival_hold_of(v, with).is_some()`, public `coalition_target(v) == Some(with)`, or `pact.target == with`.
  - Betrayal, insolvency, and oath exits preserved: `v.economy.bankruptcy.is_some()`, `betrayed(v, with, v.team)`, or `oath_target == Some(with)`.
- **Easy, Normal, and peaceful Hard unchanged:** `useful_shared_war_ally` is `false` whenever `difficulty != Hard` or there is no shared war. Verified by integration tests in `crates/ai/tests/diplomacy.rs` (`hard_keeps_useful_shared_war_ally_and_preserves_exits`: Hard hold, Easy/Normal unchanged, unarmed break, distant break, distant launched-pact break, exact 4% vs 5% army boundary, local `containment_target` break/hold without a lapsed coalition, victory/hold/bankruptcy/betrayal exits, and shared-war Sparta `oath_target` exit; plus `easy_and_normal_keep_alliance_war_opportunity_exit_unchanged`).

### Historical Pre-Declared Breakup Counts (`4160001..=4160240`, Before `#4281` and Pact-Bypass Removal)

Declared in advance on [`#4153#issuecomment-8227540199`](https://github.com/samcorcos/legatum/pull/4153#issuecomment-8227540199) on 240 paired 6-player random all-civilizations Hard Limited wars games (`405a53551f` base, Actions [`52792922116`](https://github.com/samcorcos/legatum/actions/runs/52792922116), vs `cbb43d6dcc` candidate, Actions [`52792929808`](https://github.com/samcorcos/legatum/actions/runs/52792929808); exact source at [`cbb43d6dcc`](https://github.com/samcorcos/legatum/blob/cbb43d6dcc0572559a2ce2578a16e01d1c5bf8f3/crates/sim/examples/coalition_audit.rs)). Keeping only the order/treaty-span counts unaffected by the withdrawn attack/settlement/truce faults:

| Outcome (240 paired LW games, `4160001..=4160240`, pre-`#4281` / pre-reach-only fix) | Base (`405a53551f`) | Candidate (`cbb43d6dcc`) | Paired Delta (95% bootstrap CI) |
|---|---:|---:|---:|
| **Primary: voluntary Alliance breaks during an active shared war** (at order time; does not test damage dealt) | 479 (1.996/g) | **223 (0.929/g)** | **-1.067/g [-1.254, -0.887] (-53.4%)** |
| Games with `>= 1` shared-war voluntary break | 198/240 | 141/240 | -57 games |
| Voluntary Alliance breaks outside shared wars | 799 (3.329/g) | 968 (4.033/g) | +0.704/g |
| All voluntary Alliance breaks | 1,278 (5.325/g) | 1,191 (4.963/g) | -0.362/g [-0.600, -0.129] |
| Repeat signings | 344 (1.433/g) | 301 (1.254/g) | -0.179/g [-0.317, -0.033] |
| Re-signings within 15 turns of exit | 82 (0.342/g) | 69 (0.287/g) | -0.054/g [-0.121, +0.008] (CI includes 0) |
| Flickers within 5 turns of exit | 2 (0.008/g) | 1 (0.004/g) | -0.004/g [-0.017, +0.008] |
| Duration of **ended alliances only** (`1,317/1,652` vs `1,231/1,568`, median / mean turns) | 25.0 / 40.9 | 30.0 / 44.8 | +5.0t / +3.9t |
| Game length / eliminations per game | 290.5 / 0.412 | 291.7 / 0.433 | +1.18 / +0.021 |

### Verification Status & Deferred Post-`#4169` Benchmarks

- **Tests & pins (on integrated `6edc0e0f20`, after `#4281` and pact-bypass removal):** all `43/43` tests in `crates/ai/tests/diplomacy.rs`, `12/12` `determinism` fixtures, Easy/Normal `default_ai_tapes`, and Hard's refreshed `scripted_hard_city_fire_tape` (`10132161190328596417 -> 5432159309295656718`) pass, along with `tools/gates/check.py` (`hygiene`, `public-claims`, `commit-identity`, `engine-invariants`).
- **Pending final benchmarks (held until `#4169` lands):** the earlier `d41b4e0143` vs `f82c7b630` `human_bench.py --mode all` (`Gate: PASS`) predates `#4281` and the pact-bypass removal. Before merge, after `#4169` (Limited wars standard) lands on `master`, run and post on `#4153`: (1) full paired `tools/sim/human_bench.py run --mode all` (`Gate: PASS`) on the final head, (2) paired `ai-bench.yml` + `tools/sim/diplomacy_metrics.py` and half-roster swap H2H strength CI, and (3) repeated paired shared-war breakup counts with the reach-only rule.

## What Remains Open

Issue [#3937](https://github.com/samcorcos/legatum/issues/3937) remains open. This change stops Hard from breaking useful shared-war alliances mid-war; it does not yet establish an increase in how many rivals attack a leader or conqueror together under Limited wars.
