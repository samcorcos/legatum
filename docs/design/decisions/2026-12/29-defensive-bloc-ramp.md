# Standing defensive blocs use a smooth deterministic ramp instead of a seeded draw

**Date:** 2026-12-29

**Decision:** For peaceful standing defensive blocs (`crates/ai/src/runaway.rs::runaway_bloc_value`, gene `defensive_bloc = 2`), replace the offensive `reachable_war_force` gate and the `wary_draw` coin flip with a smooth deterministic ramp from zero:

```text
value = raw * min(100, 4 * strength_w) / 100
```

This applies **only** when both acquainted teams (`alliance_acquainted(v)`, i.e. turn > 15) are at actual `RelationState::Peace` with the shared threat (excluding both `War` and `Alliance` on either leg), both have positive reach (`helper_reach_percent > 0`), and the partner is neither `diplomatic_target()` nor on a victory hold. Everywhere else (turns 1–15, partners already at War or allied with the threat, or leader/holder partners), the legacy `reachable_war_force` gate and `wary_draw` remain unchanged. `runaway_bloc_waives_size` and its draw also remain unchanged.

**Why:** In a 6-player game, two weaker neighbours both threatened by a stronger peaceful empire should be able to form a defensive pact before the war begins (`16-alliances-balance-of-power.md`). Previously, `runaway_bloc_value` required `reachable_war_force(threat)` (an offensive attack check) AND required both sides to independently win `wary_draw` at `strength_w%`. On 261 peaceful pincer pairs across 8 Live Hard games (`#3978`), those two gates accounted for 154 of 256 (60.2%) non-offered pairs and produced `0` mutual same-turn Alliances.

Relaxing the force gate while keeping `wary_draw` (Mode 1) merely moved blocked pairs into `wary_draw` (`90 -> 144`, `+1` offer flip across 1 game, still `0` mutual Alliances), because two independent ~20% draws agree only ~4% of the time. Scaling the whole bloc value by `min(100, 4 * strength_w) / 100` removes the draw without creating a threshold cliff a human can sit under (`1.00x -> 0`, `1.05x -> 1`, `1.20x -> 6`, `1.50x -> 17`, `2.00x -> 38`, `2.50x -> 46`), matching how every other treaty score term is deterministic.

**Replaces:** the 2026-11-08 rule "every coalition choice is a seeded draw" for this peaceful defensive-bloc valuation path only.

**Issue/PR:** #3978 (parent #3937)
