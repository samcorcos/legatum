# Joint-Campaign Coherence, Call Reconciliation, and Recruiter Non-Abandonment (Round 4, Lane 1)

Date: 2026-12-31  
Issue: [#3937](https://github.com/samcorcos/legatum/issues/3937)  
Branch: `gemini/diplo-r4-joint-campaigns`  
Base: `1925ba4051a02a35f6258bb0528591bbc9bc2bd7` (post-`#4659`, `#4668`, `#4697`, `#4731`)  
Scope: 100% AI-only, Hard-only (`1A + 1B + 1D`), confined to `crates/ai/src/diplomacy.rs`, `crates/ai/src/scripted.rs`, `crates/ai/tests/diplomacy.rs`, `.claude/skills/legatum-rules/references/diplomacy.md`, and landing/learning docs. Zero edits to `crates/core/`, `settlement.rs`, `deals.rs`, `win_plan.rs`, `plan.rs`, `military.rs`, `runaway.rs`, or `docs/status/state-of-the-ai.md`.

## Root Causes

Three coherent joint-campaign failure modes showed up in Round 3 Hard-AI diplomacy tapes:

1. **Same-turn call/declaration contradictions (1A):** `plan_diplomacy` answered incoming Calls to Arms before choosing declarations and coalition launches, so an empire could decline or accept a call against `T` while emitting `DeclareWar` against `T` on the same turn (G2 T190 Aztecs `#180` and G2 T225 India `#272`).
2. **Immediate recruiter abandonment via incoming or outgoing ordinary Peace (1B):** After an ally answered a Call to Arms and joined our exact `war_id` (or while an outgoing call/Alliance window was open), an incoming ordinary Peace offer from the target could still score positive in `response_base_score` (or Hard could send a fresh outgoing `ProposeTreaty(Peace)`) within the first two planning decisions after the ally joined, stranding the recruit in a solo war (G2 `#64`, G3 `#93`, G3 `#242`, G5 `#304`).
3. **Active-defense Security breaks (1D):** Hard broke Alliances (`BreakTreaty(Security)`) while an ally was actively fighting beside us in a shared defensive or newly joined offensive war (G4 T80 Switzerland, G5 T45/T249 India, G6 T140 Athens).

## Mechanism (Hard Only; Zero `crates/core` Edits)

1. **1A — Post-plan call reconciliation (`reconcile_call_orders`, `reconcile_final_call_replies`, `guaranteed_coalition_launch_target`):**
   - `reconcile_call_orders` runs at the end of `plan_diplomacy`, after all declaration overrides (including `rome_opening_city` and `rome_second_declaration`) and the coalition filter, storing any stripped call replies in `Planner::displaced_call_replies`.
   - `guaranteed_coalition_launch_target` treats a coalition launch as guaranteed only when we are already a standing member (`pact.members.contains(&view.team)`), not withdrawing this turn, legally able to declare War, and either the pact has already launched (`pact.launched.is_some()`) or the target has an active rival Victory Hold (`rival_hold_of(view, pact.target).is_some()`) with our team counted in `pact.parts`. It never forecasts a contingent Strength/Attacked launch (which another member's truce or simultaneous withdrawal can prevent) and never treats a same-turn `Order::Coalition { join: true }` pledge as a same-turn launch (matching `crates/core/src/diplomacy/pact.rs:730`, which launches before processing new pledges).
   - No duplicated `win_plan` veto predictor exists. Instead, `ScriptedBrain::plan_staged_with_allocation` (`crates/ai/src/scripted.rs`) calls `reconcile_final_call_replies` on the real `PlayerView` after `win_plan::refine_turn`, `joint_tactics`, and `leave_first` finish: if a `DeclareWar` was removed by `win_plan` or `leave_first`, displaced call replies for that target are restored; if a `DeclareWar` or guaranteed coalition launch survived, matching `RespondToProposal` call replies (Join or Decline) are stripped while preserving Phase 0 attacks, defensive reactions, onward calls, gifts, trades, and unrelated calls.

2. **1B — Recruiter non-abandonment cap (`recent_recruit_in`, `pending_outgoing_call_ally`, `cap_recruiter_peace`, `recruiter_peace_cap_waived`, `outgoing_caller_emergency`, asymmetric-sight counter-offer):**
   - `recent_recruit_in(v, enemy)` returns the earliest living direct ally that joined our exact `war_id` strictly after our war started (`ally_war.effective_turn > own_war.effective_turn`), whose Alliance was already effective by that join, within the first 2 planning decisions (`join_age <= 1`). The existing 5-turn `ally_recently_joined_age_in` helper is unchanged.
   - In `response_base_score`, `cap_recruiter_peace` applies `score.min(-15)` to an existing `Ok` Peace base score (preserving hard vetoes, more-negative scores, `settlement_answer`, imposed peace, deadlines, and city terms).
   - Discretionary outgoing ordinary Peace (`Order::ProposeTreaty(Peace)`) is suppressed during `recent_recruit_in` and while an outgoing call or Alliance proposal window is open (`pending_outgoing_call_ally`), counting the called/recruited ally's public army in the severe-reversal waiver (`own + ally <= 55%` of enemy) so a smaller caller calling a stronger ally does not panic out on the join turn. Genuinely tired (`front.mine.total >= TIRED_AT`) 0-city `Order::ProposeSettlement` and city settlements are never suppressed.
   - `recruiter_peace_cap_waived` allows strictly Pillar-5-safe, mutually observable emergencies only: own or third-team public Victory Hold, imposed Peace (`f.imposed_on`), a lost city on this front currently occupied by the proposer, a public severe army reversal (`own + recruit <= 55%` of enemy), or an own city at `<= 50%` HP (`<= 60%` HP for Byzantium's capital) with a visible proposer combat unit in mutual native sight (`dist <= 1`, or `dist <= UNIT_SIGHT` with mutual line of sight `los::sees` both ways) — never private full-HP `endangered_by` or fogged defenders/routes.
   - **Asymmetric-sight collapsing recruiter escape (live AI turn only):** when `plan_diplomacy` declines an incoming ordinary Peace from `enemy` during the recruiter window (`recent_recruit_in(v, enemy)`) while private local collapse holds (`outgoing_caller_emergency(enemy, recruit)`), `plan_diplomacy` emits an autonomous `Order::ProposeTreaty(Peace)` counter-offer (replacing the open incoming offer per `crates/core/src/diplomacy.rs:1300`, bypassing the AI's unsolicited `recently_refused` cooldown while keeping unsolicited cooldowns intact when no incoming offer is being countered) and strips the declined `RespondToProposal` so no duplicate diplomatic order is sent. `suggest_deal_gold` never calls `plan_diplomacy`, so deal quotes stay 100% Pillar-5-safe.

3. **1D — Active-defense Security protection (`protect_joint_defense`):**
   - Discretionary Hard `BreakTreaty(Security)`: `protect_joint_defense(with)` protects a living direct ally sharing a matching nonempty `war_id` (first 2 decisions for a later offensive join; first 5 turns for common defense, then while the ally visibly occupies an enemy city or has a visible combat unit within 6 hexes of a visible enemy combatant or city). Keeps breaks for Victory Holders, rivals within 1 VP of winning, live pacts requiring a break, and real bankruptcy upkeep relief (`treaty_upkeep > 0`).

## Deferred & Dropped Components (Pre-PR Review & Diagnostic Findings)

All component-selection diagnostics ran on earlier tuning blocks (`2370201..=2370260`, `2379001..=2379060`, `2385001..=2385180`), strictly separated from the fresh unpooled confirmation block (`2388001..=2388180`):

1. **Deferred `1C` (pre-entry Call-to-Arms distance filter) to a dedicated Round 5 PR paired with military follow-through:** ROC and multi-seed ablations proved a pure pre-entry distance filter cannot simultaneously reject `G1 #237` (10/13 steps) and retain `>= 95%` raw contributing call joins (`82.5%` raw with `2u <= 12/8`, `90.4%` raw with `1u <= 8/6` which admitted `G1 #237`). `can_strike_war_target` stays unchanged as on `master` in this PR; `1C` belongs paired with post-join campaign/pinning follow-through in Round 5.
2. **Dropped `offers_unfightable_call` (`1D-offer`) and `defer_defender_paid_peace`:** `offers_unfightable_call` cut all first proposer call refusals by only `-9.0%` (below the `>= 40%` stop rule) with only `17` speculative events (`< 30` minimum); `defer_defender_paid_peace` lacked lost-war cohort proof and restarted defender age from a later join.
3. **Removed outgoing 0-city `ProposeSettlement` guard and fixed joint-army reversal in `outgoing_caller_emergency`:** pre-PR review caught that suppressing outgoing 0-city `ProposeSettlement` blocked genuinely tired (`weariness >= TIRED_AT`) settlements; removing that guard preserves tired settlements (`r4_1b_tired_zero_city_settlement_preserved_during_recruiter_window`), while counting the called/recruited ally's army in `outgoing_caller_emergency` eliminated the remaining non-emergency `ProposeTreaty` caller panics on join turns.

## Pillar 5 (Fog of War & Deal Quote Integrity) Audit

- `recent_recruit_in` and `recruiter_peace_cap_waived` read strictly public or mutually observable `PlayerView` facts (`relations`, `standings`, lost occupied cities on this front, and damaged own cities with a visible proposer combat unit in mutual native sight within `UNIT_SIGHT`).
- Verified directly in `crates/ai/tests/diplomacy.rs` by:
  - `r4_1b_recruiter_peace_cap_pillar5_fog_invariance_and_gold_monotonicity`: verifies exact Peace base-score and `suggest_deal_gold` quote invariance across hidden non-adjacent enemies, an explored 20-row Mountain wall (`mountain_count == 20`, `v_a_expl.tiles != v_route.tiles`, `movement_path` `Some -> None`, killing `1B_private_route_waiver_in_cap`), competing offers, and genuine `DealSuggestion::Accepted` GPT quotes (with `road = 0x3f` and `map.roaded = true` so `commercial_partners` is populated), plus strict Gold monotonicity.
  - `r4_1b_collapsing_recruiter_accepts_free_peace_and_preserves_pillar5`: reproduces a collapsing recruiter (20-HP city, 3 enemy Pikemen at distance 2 in mutual sight, no local defenders, newly recruited ally) and confirms Hard accepts free Peace while preserving Pillar 5 quote invariance.
  - `r4_1b_asymmetric_sight_collapsing_recruiter_counteroffers_peace_and_preserves_pillar5` and `r4_1b_asymmetric_sight_emergency_counteroffer_bypasses_peace_cooldown`: reproduce the Hills + 6-Forests asymmetric-sight collapsing recruiter (Rome sees 3 Pikemen at dist 2; Egypt cannot see Rome), confirming `suggest_deal_gold` stays 100% Pillar-5-safe (`Accepted` at `>= 150g` regardless of hidden state) while `plan_diplomacy` emits a single legal `Order::ProposeTreaty(Peace)` counter-offer that legally replaces `#777` in `resolve_turn` (including when `settlement: Some(Default::default())` and an active `PeaceCooldown` are present, while ordinary unsolicited `PeaceCooldown` remains enforced without an incoming offer).

## Verification & Benchmarks

### 1. Frozen 6-Tape Replay Controls (`13/13` Active Controls PASS)

Re-verified on the 6 frozen Round 3 tapes (`/home/sam/.t3/diplomacy/legatum/r3/fresh/tapes/`, replayed on their recording rules revision `6dfc0bf9d9` with the exact `1A + 1B + 1D` patch):

| Component | Tape / Turn / Seat / Control | Expected | Observed | Result |
|---|---|---|---|---|
| 1A | G2 T190 Aztecs `#180` | `DeclareWar`, no `#180` | `["DeclWar(TeamId(5),b=false)"]` | **PASS** |
| 1A | G2 T225 India `#272` | `DeclareWar` + `Gift 50`, no `#272` | `["DeclWar(TeamId(5),b=false)", "Gift(PlayerId(1),50)"]` | **PASS** |
| 1A | G2 T225 Aztecs `#271` ctrl | Decline `#271` preserved | `Resp(#271, acc=false)` preserved | **PASS** |
| 1B | G2 T105 Aztecs `#64` | Decline `#64` | `["Resp(#64, acc=false)"]` | **PASS** |
| 1B | G3 T133 Egypt `#93` | Decline `#93` | `Resp(#93, acc=false)` | **PASS** |
| 1B | G3 T133 Egypt `#91` ctrl | Accept city settlement `#91` | `Resp(#91, acc=true)` | **PASS** |
| 1B | G3 T223 Egypt `#242` | Decline `#242` | `["Resp(#242, acc=false)"]` | **PASS** |
| 1B | G5 T231 Athens `#304` | Decline `#304` | `["Resp(#304, acc=false)"]` | **PASS** |
| 1D | G4 T80 Switzerland | Suppress Security break | `[]` | **PASS** |
| 1D | G5 T45 India | Suppress Security break | `[]` | **PASS** |
| 1D | G5 T249 India | Suppress Security break | `[]` | **PASS** |
| 1D | G6 T140 Athens | Suppress Security break | `[]` | **PASS** |
| 1D | G6 T230 Sparta ctrl | Preserve survival Peace offer | `["PropPeace(TeamId(5))"]` | **PASS** |

(`1C` controls and `1D-offer` controls are intentionally out of scope because `1C` is deferred to Round 5 and `offers_unfightable_call` was dropped.)

### 2. Unpooled Fresh 120-Seed, 180-Seed, & Matched 600-Seed Confirmations (`2388001..=2388600`)

Strictly unpooled fresh confirmation seeds (never used for tuning; never touching `3100001+`/`3200001+`). All games ran 6-player `--random-all-factions --difficulty hard` with Industry, Missions, and Deals (`0` panics across all `1,200` games). The 120-seed/180-seed table below ran on `master` (`1925ba4051`) vs `5d6545e3c8` (prior to the 1-line `PeaceCooldown` fix in `555d062056`); the reconciled 600-seed audit (`2388001..=2388600`, below) ran directly on actual candidate `19a221fe1e` (identical Rust to `555d062056`) vs `3835ba6868` and matched `5d6545e3c8` identically on all 180-seed totals (`peaces`, `paid`, `acc`, `no_ans`, `alliances`, `pacts`). Because `crates/core/src/diplomacy.rs` attaches `proposal.settlement = Some(...)` to every `TreatyKind::Peace` proposal, the harness tracks the exact originating order (`ProposeTreaty` vs `ProposeSettlement`) and caller weariness (`< 60` vs `>= TIRED_AT 60`) separately.

| Metric (`1925ba4051` vs `5d6545e3c8`) | `00` (120s) | `1A+1B+1D` (120s) | 120s Δ | `00` (180s) | `1A+1B+1D` (180s) | 180s Δ | Stop Rule |
|---|---:|---:|---|---:|---:|---|---|
| Panics / Avg turns | 0 / 271.8t | 0 / 274.3t | 0 / +2.5t | 0 / 273.9t | 0 / 274.1t | 0 / +0.2t | 0 panics (**PASS**) |
| 1A Contradictions (dec / acc) | 9 / 25 | 0 / 0 | **0 / 0** | 13 / 34 | 0 / 0 | **0 / 0** | `0` (**PASS**) |
| 1A Call lapsed (`AlreadyAtWar` / `No answer`) | 45 / 4 | 47 / 6 | +2 / +2 | 65 / 7 | 71 / 11 | +6 / +4 | 100% `units_inside` (`0` avoidable timeouts, `0` 1A lapses) |
| 1B Vol ord `ProposeTreaty` exits `<=2t` (`w<60`) | 11/322 (3.42%) | 1/312 (0.32%) | **-90.6% rate / -90.9% per game** | 20/471 (4.25%) | 1/455 (0.22%) | **-94.8% rate / -95.0% per game** | `>=50%` drop (**PASS**) |
| 1B Same-boundary / tired `ProposeSettlement` (`w>=60`) / city / imp | 2 / 4 / 3 / 0 | 1 / 2 / 3 / 0 | preserved | 3 / 7 / 5 / 0 | 1 / 3 / 5 / 0 | preserved | Tired & city kept (**PASS**) |
| 1B Immediate caller exits (`<=2t`) vs active Victory Hold target (all / vol-ord) | 0 / 0 | 0 / 0 | **0 -> 0** | 0 / 0 | 0 / 0 | **0 -> 0** | No increase (**PASS**) |
| Accepted calls (raw) | 322 | 312 | **96.9%** | 471 | 455 | **96.6%** | `>=70%` (**PASS**) |
| Raw contributing call joins | 232 | 229 | **98.7%** | 335 | 326 | **97.3%** | `>=95%` raw (**PASS**) |
| Combined contributing (`contrib + aw_contrib`) | 271 | 273 | **100.7%** | 391 | 389 | **99.5%** | `>=95%` (**PASS**) |
| Zero-contrib / completed calls | 89/317 (28.1%) | 81/305 (26.6%) | -1.5 pp | 130/458 (28.4%) | 125/446 (28.0%) | -0.4 pp | (`1C` deferred to R5) |
| 1D Active-def Security exits / episodes | 68/1,392 (4.89%) | 23/1,444 (1.59%) | **-67.4% drop** | 105/2,126 (4.94%) | 33/2,198 (1.50%) | **-69.6% drop** | `>=40%` drop (**PASS**) |
| Alliances formed | 737 | 758 | **102.8%** | 1,154 | 1,168 | **101.2%** | `>=90%` (**PASS**) |
| Pact launches | 243 | 257 | **105.8%** | 358 | 370 | **103.4%** | `>=95%` (**PASS**) |
| Shared wars both contrib | 665/975 (68.2%) | 668/994 (67.2%) | -1.0 pp | 996/1,476 (67.5%) | 985/1,485 (66.3%) | -1.2 pp | — |
| Avg war duration / Betrayals | 14.84t / 51 | 14.93t / 55 | +0.6% / +4 | 14.85t / 74 | 14.95t / 71 | +0.7% / -3 | — |

#### Reconciled 600-Seed Audit on Actual Candidate Rust (`2388001..=2388600`, `1,200` games, `0` panics)

Evaluated directly on `3835ba6868` (`00`) vs `19a221fe1e` (`1A+1B+1D`, identical Rust to `555d062056`) across four windows: `180s` (`..180`), `240s` (`..240`), disjoint fresh `360s-new` (`2388241..=2388600`), and combined `600s` (`2388001..=2388600`).

| Metric (`3835ba6868` vs `19a221fe1e`) | `180s` (`..180`) | `240s` (`..240`) | `360s-new` (`241..600`) | **`600s` (`001..600`)** | 600s Verdict |
|---|---|---|---|---|---|
| Panics / Avg turns | `0` / `274.94 -> 275.06t` | `0` / `274.48 -> 274.60t` | `0` / `275.87 -> 273.41t` | **`0` / `275.31 -> 273.88t`** | **PASS** (`-0.52%`) |
| 1A Contradictions (`dec / acc`) | `13/34 -> 0/0` | `14/39 -> 0/0` | `22/46 -> 0/0` | **`36/85 -> 0/0`** | **PASS (`0/0`)** |
| 1A `No answer` call lapses | `7 -> 11` | `11 -> 16` | `27 -> 28` | **`38 -> 44`** | **PASS** (`100%` `units_inside`: `38/38` in `00`, `44/44` in `cand`; `0` avoidable timeouts, `0` 1A lapses) |
| 1B Vol ord `ProposeTreaty` `<=2t` (`w<60`, excl. same-bnd) | `17 -> 0` (`-100%`) | `19 -> 0` (`-100%`) | `17 -> 4` (`-76.5%`) | **`36/1,541 (2.34%) -> 4/1,501 (0.27%)`** | **PASS (`-88.9%`/g, `-88.6%`/join)** |
| 1B Immediate caller exits (`<=2t`) vs active Victory Hold | `0/0 -> 0/0` | `0/0 -> 0/0` | `0/0 -> 0/0` | **`0/0 -> 0/0`** | **PASS (`0 -> 0`)** |
| 1D Matched common-defense discretionary Security exits (S1, non-exempt) | `109/1,103 (9.88%) -> 17/1,140 (1.49%)` (**`-84.9%`**) | `149/1,427 (10.44%) -> 25/1,486 (1.68%)` (**`-83.9%`**) | `211/2,121 (9.95%) -> 44/2,135 (2.06%)` (**`-79.3%`**) | **`360/3,548 (10.15%) -> 69/3,621 (1.91%)` (`-81.2%`)** | **PASS (`>=40%` drop)** |
| 1D Matched common-defense RAW discretionary Security exits (S1c, zero exemptions) | `130/1,103 (11.79%) -> 64/1,140 (5.61%)` (**`-52.4%`**) | `179/1,427 (12.54%) -> 87/1,486 (5.85%)` (**`-53.3%`**) | `241/2,121 (11.36%) -> 106/2,135 (4.96%)` (**`-56.3%`**) | **`420/3,548 (11.84%) -> 193/3,621 (5.33%)` (`-55.0%`)** | **PASS (`>=40%` drop even raw)** |
| Accepted calls / Raw contributing call joins | `471->455 (96.6%)` / `315->309 (98.1%)` | `622->591 (95.0%)` / `405->396 (97.8%)` | `919->910 (99.0%)` / `618->603 (97.6%)` | **`1,541->1,501 (97.4%)`** / **`1,023->999 (97.7%)`** | **PASS (`>=70%` / `>=95%` raw)** |
| Combined contributing (`contrib + aw_contrib`) | `371->370 (99.7%)` | `469->472 (100.6%)` | `707->728 (103.0%)` | **`1,176->1,200 (102.0%)`** | **PASS (`>=95%`)** |
| Alliances formed / Pact launches | `1,154->1,168 (101.2%)` / `358->370 (103.4%)` | `1,566->1,567 (100.1%)` / `486->494 (101.6%)` | `2,380->2,381 (100.0%)` / `750->701 (93.5%)` | **`3,946->3,948 (100.1%)`** / **`1,236->1,195 (96.7%)`** | **PASS (`>=90%` / `>=95%`)** |
| Total paid Peaces | `339 -> 337 (-0.59%)` | `440 -> 437 (-0.68%)` | `715 -> 675 (-5.59%)` | **`1,155 -> 1,112 (-3.72%)`** | Decreased |
| **Exact `chronicle.py` bloodless paid Peace** (`abs(g)+30*abs(gpt)>0`, 0 dmg & 0 kills both sides) | `14/180` -> `17/180` (`+21.4%`; seeds `4` vs `7`, `p=0.5488`) | `16/240` -> `21/240` (`+31.25%`; seeds `6` vs `10`, `p=0.4545`; count flip `p=0.3629`) | **`14/360 (0.0389/g)` -> `13/360 (0.0361/g)` (`-7.14%`; seeds `8` vs `6`, `p=0.7905`; flip `p=1.0000`)** | **`30/600 (0.0500/g)` -> `34/600 (0.0567/g)` (`+13.33%`; seeds `14` vs `16`, `p=0.8555`; flip `p=0.6194`)** | **Approved §3 pooled exception (Campaign Lead, 2026-12-31: 1 event over `33` cap; `-7.14%` on 360s-new, `p=0.8555`, `0/34` `join_age <= 1`)** |
| Subset: proposer-paid bloodless (`gold > 0 \|\| gpt > 0`) | `10 -> 11 (+10.0%)` | `12 -> 13 (+8.33%)` | `11 -> 9 (-18.18%)` | **`23 -> 22 (-4.35%)`** | Decreased |

**Bloodless paid-Peace audit & Campaign Lead–approved §3 exception (2026-12-31):** On the exact `chronicle.py:398–405` metric (`abs(gold) + 30*abs(gpt) > 0` in either direction with `0` unit dmg, `0` city dmg, and `0` kills on both sides), the earlier `240`-seed window (`16 -> 21`, `+31.25%`; binary paired seeds `6` vs `10` because `seed=2388213` had two events, exact McNemar `p = 0.4545`, exact paired count sign-flip `p = 0.3629`) and combined `600`-seed total (`30 -> 34`, `+13.33%`, one event above the `33` allowed at `+10%`; binary paired seeds `14` vs `16`, exact McNemar `p = 0.8555`, exact paired count sign-flip `p = 0.6194`) sit above the nominal `+10%` ratio cap because baseline incidence is only `0.050/game` (`30` events across `600` games, Poisson 1-sigma SE `= ±5.5` events `= ±18.3%`). The `#3937` Campaign Lead explicitly approves this one-event pooled §3 exception (keeping the `600`-seed pooled evaluation where pact retention passes at `96.7% >= 95%`, whereas the `360`-seed fresh sub-block alone is `93.47%` on pact launches) based on three independent diagnostics: (1) on the **disjoint fresh `360`-seed confirmation (`2388241..=2388600`, `720` games)**, exact bloodless paid Peaces **fell `14/360 -> 13/360 (-7.14%)`**, directly meeting `<= +10%`; (2) total paid Peaces fell `1,155 -> 1,112 (-3.72%)` and proposer-paid bloodless Peaces fell `23 -> 22 (-4.35%)`; and (3) auditing actual **ally recruitment `join_age`** (not `war_age`) on every single candidate bloodless paid Peace across all `600` seeds confirms **`0 / 34`** (`0 / 21` on `240s`, `0 / 13` on `360s-new`) had a `1B` recruiter window (`join_age <= 1`) on either side at either proposal creation or acceptance (`1 / 34` had any strictly later recruit at all, with `join_age > 1`).

**Reconciliation of Security-exit definitions (`1D`):** An intermediate `240s` audit (`ext240`) counted all `BreakTreaty(Security)` across **all** shared wars ignoring `war_id` (lumping separate unrelated wars and offensive wars outside matched defense, giving `390/2,511 -> 335/2,548` [`-15.4%`] on `180s`, `542/3,292 -> 451/3,348` [`-18.2%`] on `240s`, and `1,333/8,138 -> 1,089/8,275` [`-19.7%`] on `600s`). Reconciled on the actual candidate across all `600` seeds, every matched common-defense definition passes the `>= 40%` stop rule: active matched common-defense non-exempt discretionary `BreakTreaty(Security)` (`S1`) fell **`360/3,548 -> 69/3,621 (-81.2%)`**, all-ages non-exempt (`S1b`) fell **`408/3,548 -> 166/3,621 (-60.1%)`**, zero-exemption raw discretionary (`S1c`) fell **`420/3,548 -> 193/3,621 (-55.0%)`**, exact `protect_joint_defense` scope (`S3`) fell **`456/5,172 -> 69/5,217 (-85.0%)`**, and even all `TreatyEnded(Security)` in matched common defense including eliminations (`S6`: `420->193` discretionary + `53->49` eliminations) fell **`473 -> 242 (-49.9%` per episode)**.

**Exact `No answer` call lapse audit (`2388001..=2388600`, `600s`):** Every single `No answer` lapse in both arms (`38/38` in `00`, `44/44` in `1A+1B+1D`) is a `units_inside` territory block (`"You can't join this War while you have units in their territory"`): `31/38` (`00`) and `37/44` (`1A+1B+1D`) had `units_inside > 0` on both `created` and `respond_by`; `5/38` (`00`) and `2/44` (`1A+1B+1D`) were clear at creation and became blocked at `respond_by`; and `2/38` (`00`) and `5/44` (`1A+1B+1D`) submitted `Join` at `respond_by` and failed at resolution with units-in-territory. There are `0` avoidable timeouts, `0` failed `DeclareWar` drops, `0` active-pact drops, and `0` illegal-join lapses in either arm.

### 3. Fresh 1,200-Seed (`2,400`-Game) Half-Roster Swap H2H on GitHub Actions (`ai-bench.yml`)

- **Actions Run:** [`52996659423`](https://github.com/samcorcos/legatum/actions/runs/52996659423) (`20/20` shards × `60` games = `1,200` paired seeds `2389001..=2390200`, `2,400` total games, `6p` `--random-all-factions`, `--difficulty hard`, Industry + Deals + Missions, `0` panics, `0/1` draws; measured on `5d6545e3c8` prior to the 1-line `PeaceCooldown` fix in `555d062056`, which showed zero divergence across `2388001..=2388180`).
- **Temporary scratch swap SHAs (deleted remotely and locally):** Arm A `d69fbdf328` (7 ON: Switzerland, India, Byzantium, Germany, Celts, Mongols, Sparta; 6 OFF) vs Arm B `62cc741f19` (swapped), branched from `1925ba4051` vs finalized `1A + 1B + 1D`.
- **Headline (`ci_lo > -1.50 pp/seat` gate: PASS):**
  - **ON:** `1,234 / 7,200` (`17.139%/seat`), mean VP `6.127`
  - **OFF:** `1,165 / 7,200` (`16.181%/seat`), mean VP `6.102`
  - **Paired seed-level delta:** **`+0.958 pp/seat`** (`+69` net wins), `SE = 0.399`
  - **10,000-resample bootstrap 95% CI:** **`[+0.181, +1.750] pp/seat`** (normal 95% CI `[+0.176, +1.741] pp/seat`) — statistically significant gain, strictly above `-1.50 pp/seat` (Half A `+35` wins, Half B `+34` wins)
  - **Seed pairs ON>OFF / ties / OFF>ON:** `121 / 992 / 87` (exact two-sided McNemar `p = 0.0219`)

| Faction | Arm ON | Seats/arm | ON wins (WR) | OFF wins (WR) | Delta (pp) |
|---|---|---:|---:|---:|---:|
| Athens | B | 518 | 122 (23.55%) | 110 (21.24%) | +2.32 |
| Aztecs | B | 558 | 65 (11.65%) | 54 (9.68%) | +1.97 |
| Byzantium | A | 592 | 56 (9.46%) | 54 (9.12%) | +0.34 |
| Celts | A | 556 | 82 (14.75%) | 73 (13.13%) | +1.62 |
| Egypt | B | 549 | 101 (18.40%) | 108 (19.67%) | -1.28 |
| Germany | A | 531 | 88 (16.57%) | 72 (13.56%) | +3.01 |
| Inca | B | 559 | 121 (21.65%) | 114 (20.39%) | +1.25 |
| India | A | 545 | 83 (15.23%) | 72 (13.21%) | +2.02 |
| Mongols | A | 565 | 85 (15.04%) | 96 (16.99%) | -1.95 |
| Rome | B | 549 | 126 (22.95%) | 127 (23.13%) | -0.18 |
| Russia | B | 542 | 98 (18.08%) | 86 (15.87%) | +2.21 |
| Sparta | A | 545 | 152 (27.89%) | 141 (25.87%) | +2.02 |
| Switzerland | A | 591 | 55 (9.31%) | 58 (9.81%) | -0.51 |

### 4. `human_bench.py run --mode all` (`Gate: PASS`)

Paired run (`1925ba4051` `master` vs finalized `1A + 1B + 1D`, `3/3` parts, `0` panics):

- **Proxy (`16/16` paired 6p random-all-factions games, seeds `1..16`):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0.0 pp`, `p = 1.0000`), Proxy win rate `0/16 -> 0/16`, Proxy survival `7/16 (43.8%) -> 6/16 (37.5%)`, median Hard win turn `T270 -> T272`, stalls/draws `0/0`.
- **Checkpoints (`14` checkpoints, `224` paired runs):** `128/224 (57.1%) -> 128/224 (57.1%)` (`+0.0 pp`, flips `+0/-0`, `p = 1.0000`).
- **Recorded human games (`4` games, `256` pooled runs/mode):** `0` regressions across all `hybrid`, `storm`, and `race` metrics.

### 5. `tools/sim/compare_games.py` (`HEAD` vs `1925ba4051`)

| Games | Game | First difference | Reason |
|---|---|---|---|
| Normal and random seats, 80 turns | `game-00000-seed-18446744073709551613` | none | Identical orders (non-Hard seats) |
| Normal and random seats, 80 turns | `game-00001-seed-18446744073709551614` | none | Identical orders (non-Hard seats) |
| Normal and random seats, 80 turns | `game-00002-seed-18446744073709551615` | turn 68: the AI gave different orders | All-Hard fixture (`Hard` diplomacy change) |
| All Hard, 160 turns | `game-00000-seed-3200001` | turn 121: the AI gave different orders | Hard diplomacy change |
| All Hard, shipped rules, 160 turns | `game-00000-seed-3200001` | turn 86: the AI gave different orders | Hard diplomacy change |

### 6. Tests, Mutations, and Gates

- **Unit & Integration Suites:** `cargo test -p legatum-ai --release` (`1,530` unit tests + all integration tests) and `cargo test -p legatum-sim --profile ci-test` (`149` unit tests + `builds_agree` + integration/example tests) — **PASS**.
  - Unit tests (`crates/ai/src/diplomacy.rs`): `r4_1a_reconcile_call_orders_matrix`, `r4_1a_reconcile_after_rome_override_kills_early_reconcile_mutation`, `r4_1b_recent_recruit_and_cap_recruiter_peace_matrix`, `r4_1d_protect_joint_defense_matrix`, plus updated `call_to_arms_from_targets_enemy_is_untouched_when_declaring_on_target`.
  - Integration tests (`crates/ai/tests/diplomacy.rs`): `r4_1b_recruiter_peace_cap_pillar5_fog_invariance_and_gold_monotonicity`, `r4_1a_resolve_turn_lapses_superseded_call_without_contradiction`, `r4_1a_own_hold_bomber_win_plan_veto_restores_final_turn_call_reply`, `r4_1a_contingent_strength_pact_does_not_strand_final_turn_call`, `r4_1b_collapsing_recruiter_accepts_free_peace_and_preserves_pillar5`, `r4_1b_asymmetric_sight_collapsing_recruiter_counteroffers_peace_and_preserves_pillar5`, `r4_1b_asymmetric_sight_emergency_counteroffer_bypasses_peace_cooldown`, and `r4_1b_tired_zero_city_settlement_preserved_during_recruiter_window`.
- **Lint & Format:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `python3 tools/gates/check.py HEAD --base origin/master --checks-only --skip art` — **PASS (0 warnings)**.
- **Mutation Verification (`11/11` KILLED, every mutation exit 101):**
  1. `1A_disable_reconcile` -> KILLED by `r4_1a_reconcile_call_orders_matrix`
  2. `1A_move_reconcile_before_rome` -> KILLED by `r4_1a_reconcile_after_rome_override_kills_early_reconcile_mutation`
  3. `1A_same_turn_pledge_strips_call` -> KILLED by `r4_1a_reconcile_call_orders_matrix`
  4. `1A_contingent_strength_strips_call` -> KILLED by `r4_1a_contingent_strength_pact_does_not_strand_final_turn_call`
  5. `1A_disable_win_plan_restore` -> KILLED by `r4_1a_own_hold_bomber_win_plan_veto_restores_final_turn_call_reply`
  6. `1B_max_instead_of_min` -> KILLED by `r4_1b_recent_recruit_and_cap_recruiter_peace_matrix`
  7. `1B_ignore_war_id` -> KILLED by `r4_1b_recent_recruit_and_cap_recruiter_peace_matrix`
  8. `1B_earliest_to_latest_helper` -> KILLED by `r4_1b_recent_recruit_and_cap_recruiter_peace_matrix`
  9. `1B_private_route_waiver_in_cap` -> KILLED by `r4_1b_recruiter_peace_cap_pillar5_fog_invariance_and_gold_monotonicity`
  10. `1B_suppress_tired_settlement` -> KILLED by `r4_1b_tired_zero_city_settlement_preserved_during_recruiter_window`
  11. `1B_emergency_counter_cooldown` -> KILLED by `r4_1b_asymmetric_sight_emergency_counteroffer_bypasses_peace_cooldown`
