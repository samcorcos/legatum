# Aircraft never healed (fixed in rules 134)

Date: 2026-12-11

- **What we found:** before rules 134, a based aircraft never regained health. `rules::air` wrote the duel HP back to the hangar ("survivors keep their wounds") and nothing else ever raised `Aircraft::hp` except the +20 on a level-up. Ground healing (`units::heal_and_fortify`) runs over `GameState::units` only, and aircraft live in `GameState::aircraft`, so they fell outside it. A Bomber that lost an interception stayed weak for the rest of the game, and its weaker strikes (strength scales with health) made it ever more likely to die in the next duel.
- **Fix:** `air::heal_resting` at the end of the air ranged phase heals every aircraft that had no order and fought no duel by `air::resting_heal` (20, +10 with Mass Mobilisation), the home-territory rate. The `busy` set is built inside the phase from `seen` (every ordered or evacuating plane) and `ghosts` (every striker and interceptor).
- **Gotcha:** aircraft "Wait", "Stay on guard" and "Skip" are client-only (`store.airHeld`), not engine orders, so the engine already treats them as resting. The Heal button is therefore also client-only (`Hold.healing`): it keeps the plane answered until full, and the engine heals it because it has no order.
- **AI:** `ai::air::REST_BELOW_HP` (50) keeps a badly damaged plane home unless its strike is a sure kill.
