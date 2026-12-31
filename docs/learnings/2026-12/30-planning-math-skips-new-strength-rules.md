## 2026-12-30: A new strength rule must reach the AI's own damage estimates

- **Cause:** battles and forecasts applied the easier AI cut (#4324), but the AI also estimates damage from raw unit stats in several places: `search/joint_tactics.rs`, `modernization.rs`, `production.rs::military_purchase_score`, `plan.rs` and `military.rs`. There an Easy Spearman still counted as strength 20 instead of 16. Codex's review found the first three.
- **Second trap:** `opportunity.rs` and `plan.rs` guess at a hidden defender by copying one of our own units and changing its owner. The copy kept our cut, not the defender's.
- **Third trap:** `melee_city_trade_v2` floored the attacker's strength at 1. Core has no floor; `combat::damage` bounds the difference instead. It only showed once several penalties stacked on a wounded unit.
- **What to do:** when a rule changes unit strength, search `crates/ai` for `unit_stats_for`, `unit_stats_of`, `combat::damage` and `base_damage`, and check each. Compare the estimate with `battle::plan_fight` at every level, as `melee_city_trade_v2_matches_core_plan_fight` does.
