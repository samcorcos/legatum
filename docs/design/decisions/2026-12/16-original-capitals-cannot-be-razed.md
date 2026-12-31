# Decision: Original capitals cannot be razed, including by the Celts (`#2044`, Rules 160)

- **Date:** 2026-12-16
- **Decided by:** The maintainer, recorded on `#2044` (Option A)
- **Supersedes:** 2026-11-01 ("all cities razable" / Celtic capital sack) and the 2026-11-22 Rules 50 Celtic permanent `CapitalSacked` VP exception.

## Problem
Every other empire had to hold a captured rival original capital to keep its `+1 VP`, exposing the point to recapture. The Celts were the sole exception: sacking a rival original capital destroyed the city and banked `+1 VP` permanently (`Player::capitals_sacked` / `VpSource::CapitalSacked`), making it impossible for anyone to contest or reclaim that point.

## Decision (Option A)
1. **Original capitals cannot be razed by any empire, including the Celts:**
   - Voluntary `Order::Raze { razing: true }` is rejected on any `City::original_capital` (`crates/core/src/rules/cities.rs::validate_city_order`, `process_razing`).
   - The Celtic automatic sack (`crates/core/src/rules/battle.rs::capture_city`, `forecast.rs`, `crates/ai/src/victory.rs::sacks_city`, `crates/ai/src/opportunity.rs::sack_gold_value`) applies only when `!original_capital` and `founder != captor`. Celts keep a captured rival original capital via normal capture (no sack Gold, no warband camp) and must hold it for its `+1 VP` like every other empire.
   - Permanent `VpSource::CapitalSacked`, `Event::CapitalSacked`, `Player::capitals_sacked`, and `PlayerPublic::capitals_sacked` are removed.
2. **Player-facing copy:** Celts drawback reads `"Celts burn the cities they capture, except original capitals."`
3. **Out of scope:** Bombardment-to-zero-population destruction (`rules/bombard.rs`, rules 141) is unchanged (separate mechanic, awards 0 VP).
   Changed on 2026-12-30: ranged fire now stops at 1 population, so it no longer destroys capitals or any other city ([decision](30-ranged-fire-stops-at-one-population.md)).
