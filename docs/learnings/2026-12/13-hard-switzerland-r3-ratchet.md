# Hard Switzerland R3 — Neutral Result: Clean Hard Table Did Not Clear `p < 0.05` (Closes #1732)

- **Date:** 2026-12-13
- **PR / Branch:** PR #1734 (`gemini/switzerland-ratchet-r3`)
- **Outcome:** **Neutral / no shipped AI change.** Closed under the `#1732` design-review stop rule (`p < 0.05` required on the untouched 1,024-game held-out run). All Rust, replay-pin, and `docs/status/state-of-the-ai.md` changes were reverted to `origin/master`.

## Campaign Summary (26 Candidates Screened on 6-Player All-13-Faction Hard FFA)

Across 26 candidates tested against `origin/master`, Hard Switzerland already sits near the 6-player FFA fair share (`13.5%–16.7%` across untouched banks) and no candidate cleared the `p < 0.05` held-out bar:

- **Early defense & garrison experiments (`v14`, `v15`, `v20`, `v21`):** Raising the early peacetime `army_banker` floor (`2 -> 3` while `<= 2` cities and unwalled) or disabling `army_banker` regressed `-1.4 pp` to `-1.8 pp` by slowing early expansion/economy; raising `SWISS_MASONRY_VALUE` was a near-no-op (`+3/-2` flips) because Masonry was already Hard Switzerland's first tech.
- **War discipline & hoard-saving experiments (`v9`, `v12`, `v17`, `v18`, `v19`, `v22`, `v23`, `v24`):**
  - `campaign_contain_only = 1` (`v22`) screened `+1.8 pp` (`+30/-21`) on 512 games (`49085851908`) but regressed `-1.1 pp` (`171/1,024 -> 160/1,024`, `+53/-64`, `p = 0.355`, `VP Share Δ -0.20 pp`) on 1,024 untouched held-out games (`49087250360`).
  - Raising `surplus_purchase_percent` (`100 -> 350`) with `currency_bias`/`banking_bias`/`swiss_market_priority` (`v24`) regressed `-0.6 pp` (`49091386396`), confirming Switzerland's 35% Gold-buying discount (`SWISS_BUY_PERCENT = 65`) is load-bearing.
  - Setting `swiss_hoard_any_war = 0` alone (`v23`) was flat (`+0.4 pp`, `+18/-16`, `VP Share Δ -0.01 pp`, `49089536159`).
  - Removing the `>= 1,200` Gold gate in `swiss_peace_save` (`v19`) screened `+1.8 pp` (`49078807693`) but came back flat (`+0.2 pp`, `+52/-50`, `VP Share Δ +0.01 pp`) on 1,024 held-out games (`49080123373`).
- **Final candidate (`v26` — Hard-only `BUILTIN_HARD_SWITZERLAND_DECISIONS` replacement table):**
  - **Scope differences from the original 8-gene retirement proposal:** In addition to replacing the legacy 2026-10 `BUILTIN_FACTION_DECISIONS` overrides on Hard Switzerland only, `v26` raised `HARD_SWITZERLAND_BASE_KNOBS.science` (`85 -> 100`), added `currency_bias = 100` and `storm_forecast = 2`, and its early return in `with_builtin_faction_difficulty` inadvertently skipped the November `swiss_hoard_any_war = 1` override in `BUILTIN_FACTION_DECISIONS` (returning it to `0`, which altered wartime Reserve spending in `scripted.rs:2086`).
  - **512-game fresh screen** ([run 49094998426](https://github.com/samcorcos/legatum/actions/runs/49094998426), `7ff8590d7` vs `2450c99b3`, seeds `1860001..1860512`, 0 panics): Switzerland `69/512 (13.5%) -> 75/512 (14.6%)` (`+1.2 pp`, `+57/-51`, `VP Share Δ +0.03 pp`).
  - **1,024-game untouched held-out** ([run 49096570605](https://github.com/samcorcos/legatum/actions/runs/49096570605), `0ba977b86` vs `bcf4fbd42`, seeds `1880001..1881024`, 0 panics): Switzerland `121/1,024 (11.8%) -> 135/1,024 (13.2%)` (`+1.4 pp`, flips `+105/-91`, exact two-sided McNemar **`p = 0.3531`**, `VP Share Δ +0.11 pp`).
  - **Human-play checkpoints (`tools/sim/human_bench.py`, `65e2e5c7a -> 0e9e31291`):** Passed (`Gate: PASS`), with `+17/-0` flips (`36.6% -> 44.2%`) concentrated on training checkpoints (`swiss-hold-biel` `0% -> 100%`, `war-hollow-swiss-t76` `0% -> 6.2%`); held-out checkpoints were unchanged (`28/48 -> 28/48`, `+0.0 pp`).

## Takeaway

No confirmed win-rate gain cleared `p < 0.05` on untouched held-out games (`p = 0.3531` on `v26`). Recording the negative/neutral result here and closing `#1732` without shipping unconfirmed parameter churn, freeing the ratchet track to rotate to lower-win-rate factions.
