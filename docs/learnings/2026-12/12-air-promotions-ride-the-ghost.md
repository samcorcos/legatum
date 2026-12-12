# Air promotions ride the temporary map unit

Aircraft live in `GameState::aircraft`, not `GameState::units`, so every promotion and naming path that looked a unit up by id (`check_promote`, `check_rename`, `battle_record::record`, the AI order checker in `crates/ai/src/fixture.rs`) silently skipped them. Rules 145 gives aircraft their own A/B ladder and nose-art names; what made it small:

- `promotion::veteran(state, id)` returns owner, kind, XP and perks for a unit or a based aircraft. Validation goes through it, so one check covers both.
- The perks fight without new combat code: `air::ghost` copies `Aircraft::promotions` (and the name, so a plane shot down is reported by it) onto the temporary map unit that stands in its city for the ranged phase. Air perks are their own `VeteranPerk` variants, so `attack_perk_bonuses` can read "not ranged" as "air duel" without touching ground perks.
- `battle_record::record` runs after the ghosts are written back, so it must look in `state.aircraft` too, or a plane's record never fills.
- `PromoteUnit` is not an air mission (`air::mission_plane`), so it never uses the aircraft's one order. Keep it that way: the client's `clearAirOrder` filters by `plane`, and `PromoteUnit` carries `unit`.
- Range perks were left out on purpose: strike range is read from `data` constants in at least ten AI and UI places (`BOMBER_RANGE` etc.), so a range perk would have to touch all of them to keep forecasts and AI honest.
