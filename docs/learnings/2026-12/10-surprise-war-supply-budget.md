# Surprise wars cancel resource leases and block occupied deposits before spending

- **Date:** 2026-12-10
- **Refs:** Issue #1452 / PR #1453
- **Observed in:** `web-1796771755044-6fd0324499330800-4d2047dee2fa7800` (T55–T56)

## Mechanism

In `crates/core/src/rules/mod.rs::resolve_turn`, `diplomacy::declare_surprise_wars` runs in step 0 — **before** unit upgrades, Siege purchases, city purchases/production, and aircraft upgrades. It immediately:

1. Puts the declarer at War with the surprise-war target and any eligible direct defensive `Alliance` partners (`Event::WarJoined`), calling `cancel_lapsed_resource_deals_in`.
2. Re-evaluates `resources::spare` live during subsequent spending phases (`supplied_ignoring_levy` + `net_resource_transfer`).

Two subtleties follow:

- **Surviving outgoing exports reallocate freed deposit supply immediately.** Because `effective_resource_transfers` allocates each supplier's deposit supply across surviving nominal contracts in insertion order, cancelling an active export frees only `exported_before - min(deposit_supply_after, surviving_nominal_exports)` — not the full cancelled export.
- **Newly hostile occupiers block non-city deposits on the same turn.** A visible military unit from an Open Borders partner standing on one of our non-city strategic deposits becomes hostile in step 0, so `supplied_ignoring_levy` drops that deposit's supply immediately even before `update_supply` runs at the turn boundary.

## Takeaway

AI pre-submission supply budgeting (`crates/ai/src/supply.rs::budget`) should reuse core's typed `DiplomacyView::actions` preview (`blocked_reason`, `effective_turn`, `new_wars`) and `DiplomacyView::effective_resource_transfers` rather than reading nominal `ActiveResourceDeal::amount` or re-implementing war-legality rules.
