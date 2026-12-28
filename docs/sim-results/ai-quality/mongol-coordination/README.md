# Mongol campaign decision investigation

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

A game played as the Mongols against five Hard rivals under rules 67 exposes two distinct decision gaps: strategic target selection can favor a campaign that has no current funded opening, and final movement reconciliation can turn a tactical attack order into a skipped turn. Neither finding establishes that removing the corresponding safeguard improves full-game wins. This report changes no AI behavior.

Refs #467. Related investigations: #465 (settlement) and #466 (rival operation delivery).

## Replay and experiment identity

The recording contains 162 resolved turns. A compatible baseline built at `320eb401` reproduces **162/162 state hashes and 730/730 rival strategic seat-turns**. The trace was rerun with `--army-detail --war-detail --peace-detail`: again zero mismatches. `plan.rs`, `campaign.rs` and `movement.rs` are unchanged between that baseline and this report's base, `6c5e57d3`.

The raw recording, seed, game identifier, player identifiers and full states remain private. Unit and city numbers below identify in-game entities, not people. Access to the original private inputs is required to reproduce this particular game; no public fixture is claimed.

## T104: an attainable opening loses to a more valuable Swiss plan

At the start of T104 the Mongols are already at war with Switzerland. The recorded orders declare on Athens and move four mounted units toward city 32. Resolution produces three attacks and captures that frontier city. The shadow Hard instead selects a Swiss campaign and makes no declaration against Athens.

The war diagnostic gives the competing plan values (internal score units, not percentages):

| Candidate | Value | Important terms |
| --- | ---: | --- |
| Swiss city 7 | 2,477 | capture 1,253; supply 1,253; failed siege −18; rival objective +29; era deficit −40 |
| Athenian capital, city 3 | 1,734 | capture 2,433; second front −109; broken peace −86; peace credibility −190; abandoning declared war −300; other terms |
| Swiss city 5 | 1,341 | capture 1,443; failed siege −91; objective +29; era deficit −40 |

However, `campaign_against` produces no funded outlook for the Swiss cities. The same diagnostic reports a feasible Athenian city 32 outlook: two turns, zero march turns and an odds field of 51. The Athenian alternative on the priced candidate list is its capital, **not** this frontier city.

This is not merely an inability to see Athens or a universal ban on second fronts. The own-view diagnostic can find the frontier opportunity, while the chosen candidate and eventual movement point elsewhere. Nor is the Swiss plan score necessarily a numerical bug: its supply value is a real consideration, and existing wars may retain a staging plan while assembling a force.

Relevant source boundaries:

- `plan.rs::campaign_candidates` collects selected nominations (active campaign, opportunity strike, conquest target, routed target, qualifying wall staging, objective-related candidates and diplomatic campaigns). All executable frontier candidates are added only when `campaigns.plan.fronts` is enabled. Candidates can use grind or wall-staging fallbacks.
- `plan.rs::campaign_outlook` uses a funded forecast, an additional campaign gate when already in reach, and a minimum-odds check. It does not offer every staging/grind fallback used in candidate pricing.
- `plan.rs::price_campaign` scores capture, supply and diplomatic consequences. These should not be confused with the narrower executable-opening test.
- `plan.rs::start_planned_campaign` and `campaign.rs::begin_campaign` still require the selected plan to be executable/funded. The trace shows no active campaign at T104, despite the high-valued Swiss plan.

The unit trace demonstrates the downstream split: units 68 and 109 get Swiss-directed orders from `campaign`; unit 59 is assigned by `guard_exposed_settlers`; units 95 and 99 move through `siege_war#3`. The recorded bundle instead directs 59, 68, 95 and 109 toward the Athenian frontier. No order is reported as dropped by legality filtering in these rows.

**Next test:** offer the own-view funded frontier opening to the same scorer alongside the existing Swiss staging candidate, preserving all diplomacy and funding costs. Trace which nomination/scoring gate changes and whether the selected campaign can actually start. Do not implement a blanket “attack Athens,” “ignore supply,” or “always open a second front” rule. The current trace establishes a nomination/execution mismatch worth testing, not which scoring weight is wrong.

## T142: one mover is parked, but the alternative changes more than that mover

The shadow Hard selects a Celtic campaign against city 35. Its diagnostic reports `campaign_against` blocked by holding a captured city. This is an explicit gate in `campaign_outlook` and `start_planned_campaign`; it is not evidence that all tactical attacks stop. Hard still resolves four army-category attacks on the turn, versus five from the recorded bundle.

The clearest per-unit divergence is Cavalry 215:

| | Recorded bundle | Shadow Hard bundle |
| --- | --- | --- |
| Start | (13,14), 100 HP | same |
| Order | explicit path toward (16,13) | `SkipUnit` |
| Resolved position | (15,13) | (13,14) |
| Attacks / ending HP | one / 78 | zero / 100 |
| Planner passes | not applicable | `focus_fire`, then `dedupe_first_steps` |

`movement.rs::dedupe_first_steps` simulates friendly occupancy and drops the lower-priority mover when reconciliation fails. Its alternative destinations are generated for retreating units; a non-retreating rejected move has no such alternative-search branch and becomes `SkipUnit`. Thus this trace identifies the pass that parked 215 and a specific missing recovery path to investigate.

**It does not prove the rejection was incorrect.** The recorded path succeeds with the recorded orders for the other units. Those orders differ from Hard's, so that path has not been shown safe or conflict-free with Hard's remaining orders. Keep friendly collision prevention and coordinated-assault integrity intact.

Other simultaneous changes matter: Hard sends EarlyTank 59 home through `defend_cities`, whereas the recorded order advances it; Cavalry 99 receives a different target through `finish_fallen_cities`; EarlyTank 72 takes a kill through `focus_fire` that it does not take in the recorded turn. It would be misleading to attribute the whole T142 benefit to Cavalry 215.

**Next test:** in the exact own-view position, hold all other Hard orders fixed and compare (a) the final Skip, (b) the proposed pre-dedupe move, and (c) a legal explicit-path alternative. Resolve the joint movement and check collisions, attacks, damage, and safety of any assault group. Only then test a general reroute/alternative-target recovery for non-retreat combat movers. A recorded-only success is insufficient to remove the dedupe guard.

## Existing paired evidence: whole bundles, not isolated gates

Three selected turns × two arms × 48 shared salts = 288 continuations. On the selected turn, one arm uses the full recorded order bundle and the other uses Hard's bundle. Both then continue under Hard until T162. Map/objectives remain fixed; dice and AI randomness are reseeded. The differences below are recorded minus Hard:

| Turn | Mean city difference | Mean VP difference (approx. paired 95% interval) | Actual Mongol wins by T162, recorded / Hard |
| --- | ---: | ---: | ---: |
| 104 | +1.625 | +1.27 [0.73, 1.81] | 0 / 0 |
| 136 | −0.417 | 0.00 [−0.48, 0.48] | 0 / 0 |
| 142 | +0.750 | +1.17 [0.83, 1.50] | 0 / 0 |

Of 288 runs, 287 remain unfinished and one ends in a loss. There are 19 reported invalid continuation orders. The actual recorded game won at T162, but this experiment does not replicate its sustained human policy. T136 does not demonstrate a benefit from its four mounted upgrades; Hard already recognizes many upgrade opportunities. The positive T104/T142 VP intervals prioritize investigation, not a claim of full-game win-rate improvement. Normal paired intervals across salts exclude uncertainty from selected turns, map generalization, multiple comparisons and continuation-policy bias.

## Reproduction

Use the compatible recording engine and an authorized private tape. Keep outputs outside Git:

```sh
AUDIT=/path/to/compatible/release/examples/decision_audit
"$AUDIT" --tape "$PRIVATE_TAPE" --out "$PRIVATE_TRACE" --seat 0 \
  --diff-only --army-detail --war-detail --peace-detail
"$AUDIT" --tape "$PRIVATE_TAPE" --out "$PRIVATE_VALUES" --seat 0 \
  --turns 104,136,142 --salts 48 --end-turn 162 --no-hybrids
python3 docs/sim-results/ai-quality/mongol-coordination/summarize.py "$PRIVATE_VALUES"
```

The summarizer reads the explicit T162 horizon, rejects replay divergence and mismatched salt sets, and emits only numeric aggregates. The generic decision-audit report template expects default relative horizon keys 20/50 and fails on this end-turn output; the table above comes directly from matching salts' T162 results.

## Recommendation and validation boundary

ChatGPT recommends testing **candidate coverage versus executability** at T104 and **post-conflict combat replanning** at T142 before tuning faction bonuses or generic aggression. Neither is an approved gameplay change in this report. Preserve the existing modernization behavior, visibility rules, defensive assignments and collision safeguards unless an isolated test demonstrates a better decision.

A subsequent implementation needs: exact-turn own-view regression, a short event-window comparison, completed-game paired outcomes with Mongol-seat-only and opponents-only arms separated, and held-out maps plus the repository AI gate. Related active planner branches must be checked before any source edit. This documentation work completes the bounded diagnosis, not the learning/implementation task in #467.
