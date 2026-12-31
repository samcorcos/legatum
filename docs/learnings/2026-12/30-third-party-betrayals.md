# Third-Party AI Pricing of Public Betrayals

Date: 2026-12-30  
Issue: [#3937](https://github.com/samcorcos/legatum/issues/3937)  
Design review: Claude Opus 5.6 Mode A (`Proceed with changes`, `/home/sam/.t3/diplomacy/legatum/R3_LANE_A_BETRAYALS.md`), coordinated with [#4272](https://github.com/samcorcos/legatum/pull/4272) (`#4172` former-ally 10-turn betrayal rule).

## Problem

Before this change, an active public betrayal record (`DiplomacyView::betrayals`, 20 turns) only stopped the betrayer from proposing an Alliance to its direct victim (`BrokenPact`). Third-party AI empires ignored the record completely: they priced Alliances and uncollateralized Gold loans as if the betrayer had a clean record. That conflicted with Diplomacy Principle 2 ("Every move has an audience") and Principle 5 ("A good name is power").

At the same time, `#4272` introduced a 10-turn post-exit betrayal window after leaving a mature Alliance, but the AI's own war planners (`alliance_war_opportunity`, non-routed declarations, calls to arms, and Hard's `plan.rs::new_war_terms`) did not yet price the third-party reputation cost of attacking a former ally during that window.

## Design (AI + UI/Forecast/Guide; Zero `crates/core` Changes)

1. **Two-touchpoint third-party pricing across all difficulties (`crates/ai/src/diplomacy.rs::third_party_betrayer`, `crates/ai/src/deals.rs::loan_allowed`):**
   - **Alliance score term `"betrayed another"`:** flat `-15` (`THIRD_PARTY_BETRAYAL_PENALTY`), placed second in `terms` directly after `"Base score"` so it is never folded into `"Other factors"` and is included in upkeep-rescue `NeedsUpkeepFunding::base_score`. No private `endangered()` / `collapsing()` waiver is added (existing `We are in danger: +15` cancels `-15` transparently without leaking private threat state).
   - **Uncollateralized loan refusal:** `deals.rs::loan_allowed` returns `false` when `third_party_betrayer(v, other)` is true. GPT-for-cash loan quotes return `DealSuggestion::Accepted { gold: 0, affordable: true }`, and credit sales of strategic resources are refused (`Ok(-100)`), while upfront cash resource sales (`resource_sell_refused`) and Open Borders remain untouched.
   - Open Borders refusal, strategic-resource surcharges, tiered penalties, and exposure multipliers were explicitly excluded.

2. **Public-facts-only record filter and stopping-the-winner waiver (`third_party_betrayer`):**
   - Operates strictly on `&PlayerView` across Easy, Normal, and Hard — never calling `shared_leader_war`, `containment_target`, `endangered`, or `collapsing`.
   - Ignores a record `b` if `v.turn >= b.until`, `b.against == v.team` (already handled by `BrokenPact`), `!v.diplomacy.met.contains(&b.against)`, `b.against` is alive and holding victory or within `NEAR_VICTORY_VP` (2) VP of its target, `pact.target == Some(b.against)`, or `v.teams_at_war(v.team, b.against)`.
   - Keeps counting `b` when `b.against` was eliminated inside the 20-turn window (finishing off a victim does not clear a betrayal record, even if the victim died within 2 VP of its target).
   - Waives the penalty (`0`) if `other` is neither holding victory nor `pact.target`, and either:
     1. A living third team (`!= v.team`, `!= other`) is holding victory and `other` is not on its Alliance side (`!v.diplomacy.side(other).contains(&holder)`), even if `v.team` is not yet at War with the holder; or
     2. `other` is at War with `pact.target` and `v.team` is at War with `pact.target` or in `pact.members`.
   - Never waives when `other` itself is holding victory or is `pact.target`.

3. **Betrayer's-side coordination with `#4272` (`betrayal_reputation_exposed`, `declare_war_is_betrayal`):**
   - `betrayal_reputation_exposed(v, target)` is true only when `target` is neither near victory nor `pact.target` and at least one living met third team is not at War with `target`.
   - When exposed:
     - `diplomacy.rs::alliance_war_opportunity` raises its threshold by `+15`.
     - `diplomacy.rs::plan_diplomacy` subtracts `15` from betraying offensive calls to arms and non-routed betraying war declarations.
     - Hard's `plan.rs::new_war_terms` adds `("betrayal reputation", -chance * 6 / 100)` when `DeclareWar { against, breach: false }` carries `action.betrayal == true` (covering both the 10-turn former-ally exit window and active GPT war-default).

4. **UI, forecast, Guide, decision entry, and rules reference in the same commit (Pillar 5):**
   - `app/src/diplomaticReplies.ts`: mapped `'betrayed another'` to `{ name: 'You betrayed another empire', down: 'You betrayed another empire.' }`.
   - `app/src/diplomacyTerms.ts` & `app/src/warPlate.ts`: shared `thirdPartyBetrayalExposed` / `thirdPartyBetrayalLine` helper used by both `betrayalLines` and `warPlateTerms`, showing `"Other AI empires will ask more for an Alliance and won't lend you Gold for <betrayalTurns> turns."` strictly when a living met third party is not at War with a non-near-victory, non-`pact.target` victim.
   - `app/src/ui/DiplomacyPanel.tsx`: keeps showing active betrayal records after the victim is eliminated (`"Betrayed <victim> on turn <turn>. Other AI empires remember until turn <until>."`).
   - `app/src/ui/GuideContent.tsx` and regenerated `app/public/guide/phone.json`: documented the third-party Alliance/loan cost and all public exceptions (unmet, at War, close to winning, coalition target, and helping stop a leader).
   - `.claude/skills/legatum-rules/references/diplomacy.md` and `docs/design/decisions/2026-12/30-third-party-betrayals.md`: documented the full rules, offensive-call penalty, non-routed declaration bypasses, and design decision.

## Verification & Benchmarks

> **Benchmark scope note:** The 2,400-game Actions half-roster swap H2H (`52858160785`), the 24-seed and 60-seed paired diagnostics (`2360001..2360060`), and paired `human_bench.py --mode all` were run on baseline `d22773f8f3` before `#4378` (R3 Lane F1), `#4169` (Limited Wars as standard), `#4382` (D1/D2), and `#4446` merged to `master`. All unit/integration/determinism/UI tests and `check.py` gates were verified on the final rebased head.

### 1. Unit, Integration, and Web Tests
- `crates/ai/src/diplomacy.rs`: `third_party_betrayer_filter_and_waiver_rules`, `third_party_betrayal_independent_of_danger_visible_in_slot_2_and_in_upkeep_rescue`, `betrayer_side_prices_reputation_in_alliance_war_opportunity_and_calls` (covering the Seed `2200202` T290–291 waiver pattern, holder/`pact.target` non-waiver, `endangered()` invariance across Easy/Normal/Hard, slot-2 visibility under max notes/terms, upkeep-rescue inclusion, eliminated victim persistence, unmet/near-victory/`pact.target`/at-war filters, and betrayer-side thresholds).
- `crates/ai/src/deals.rs`: `third_party_betrayal_refuses_loans_preserves_cash_sales_and_keeps_quotes_monotone` (GPT-for-cash returns `Accepted { gold: 0, affordable: true }`, cash resource sales and Open Borders unchanged, credit sales refused, eliminated victim still refused, waiver restores loans, strict monotonicity across `-999..=999` Gold).
- `crates/ai/src/plan.rs`: `new_war_terms_prices_betrayal_reputation_for_former_ally_window`.
- `crates/ai/tests/diplomacy.rs`: updated `sparta_expedition_target_cannot_buy_past_alliance_exit_hysteresis` to verify both the 5-turn hysteresis boundary (when Rome leaves) and `#4272`'s 10-turn former-ally betrayal deterrence (when Sparta leaves: deterred at T165, restored at T170).
- `app/`: `vitest run` (`572/572` non-Playwright test files, `7,748` passed, `0` failed; `src/artDistinct.test.ts` skipped on EC2 without Playwright Chromium) and `npm run build` passed.

### 2. Paired 24-Seed Diagnostic (`2360001..2360024`) & 60-Seed `diplomacy_metrics.py` (`2360001..2360060`)

6-player Hard `--random-all-factions`, Standard + Industry + Missions + Deals, `0` panics across all runs (baseline `d22773f8f3` vs candidate):

| Metric | Baseline (`d22773f8f3`) | Candidate | Delta |
|---|---:|---:|---:|
| **24-seed betrayals** (`2360001..2360024`) | 22 (`0.92/g`, `15/24` games) | 21 (`0.88/g`, `14/24` games) | -1 |
| **24-seed Alliances signed** | 178 (`7.42/g`) | 180 (`7.50/g`) | +2 |
| **24-seed Alliance offers / replies** | 1,482 / 1,309 | 1,475 / 1,301 | -7 / -8 |
| **24-seed `"betrayed another: -15"` reply hits** | 0 | 3 (2 declined, 1 accepted at `+20` with `+15` danger + leader war) | +3 |
| **24-seed cash / credit resource trades** | 870 / 185 | 930 / 189 | +60 / +4 |
| **60-seed betrayals** (`2360001..2360060`) | 35 (`0.58/g`, `27/60` games) | 34 (`0.57/g`, `26/60` games) | -1 |
| **60-seed Alliances signed** | 413 (`6.88/g`) | 416 (`6.93/g`) | +3 |
| **60-seed game length (median)** | 261 | 263 | +2 |
| **60-seed dead turns (median / mean / >=30)** | 21 / 27.6 / 43% | 14 / 26.7 / 38% | -7 / -0.9 / -5 pp |
| **60-seed decided turn (median)** | T240 | T242 | +2 |
| **60-seed favourite converts** | 53% (from T65) | 50% (from T65) | -3 pp |
| **60-seed second-enemy lag (median / <=20 / never)** | 55t / 27% / 0% | 55t / 27% / 0% | 0 |
| **60-seed facing 3+ lose a city** | 37% (`n=73`) | 39% (`n=69`) | +2 pp |
| **60-seed distinct winning factions** | 12 | 13 | +1 |

On seed `2360020` T175 (Player 5), `"betrayed another: -15"` appeared directly in slot 2 after `"Base score: -10"` (not folded into `"Other factors: -55"`), was cleanly offset by `"We are in danger: +15"` alongside `"Shared enemy: +25"` and `"We both fight the leader: +10"`, and still signed at `+20`.

### 3. Paired `human_bench.py --mode all`

Baseline (`d22773f8f3`) vs candidate (`3/3` parts, `0` panics):
- **Proxy-vs-Hard (`16` paired 6p random-roster games):** Hard stop rate `16/16 (100.0%) -> 16/16 (100.0%)` (`+0.0 pp`, flips `+0/-0`, `p = 1.0000`), Proxy survival `5/16 -> 5/16`.
- **Checkpoints (`14` checkpoints, `224` paired runs):** `112/224 (50.0%) -> 112/224 (50.0%)` (`+0.0 pp`, flips `+0/-0`, `p = 1.0000` across every split and category).
- **Recorded human games (`4` games, `64` runs/mode):** `0` regressions (`+0.0` across all pooled metrics).
- **Verdict:** **`Gate: PASS`**.

### 4. 1,200-Seed (`2,400`-Game) Half-Roster Swap H2H on GitHub Actions

Actions run [`52858160785`](https://github.com/samcorcos/legatum/actions/runs/52858160785) (`seeds 2361001..2362200`, 20 shards × 60 games, 6p `--random-all-factions` Hard, Half A = 7 factions ON / Half B = 6 factions ON swapped across arms, temporary swap branches deleted locally and remotely, `0` panics):
- **ON wins:** `1,190 / 7,200` (`16.528% / seat`)
- **OFF wins:** `1,210 / 7,200` (`16.806% / seat`)
- **Paired delta:** **`-0.278 pp/seat`** (`SE = 0.239`, **95% CI `[-0.746, +0.190] pp/seat`**, strictly above `-1.50 pp/seat` gate -> **PASS**)
- **Seed-pair flips:** `ON > OFF: 32`, `tie: 1,126`, `OFF > ON: 42` (exact two-sided McNemar `p = 0.2954`).
