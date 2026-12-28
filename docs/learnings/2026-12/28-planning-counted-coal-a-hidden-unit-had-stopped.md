# Planning counted Coal that a hidden unit had stopped (2026-12-28)

An upgrade passed validation and failed at resolution, turn after turn. `resources::resource_transfers` judged a deal's road by what the viewer knows while planning (`viewer = Some`) and by the true map at resolution (`None`). With a hostile unit out of sight on the road, planning had 5 Coal and resolution 1. The fog rule was deliberate and pinned by tests, so nothing looked broken from inside.

- A forecast that hides a fact for fog's sake must not also promise the player something. If resolution will refuse the order, planning has to say so, in words that give away no more than the refusal would.
- The fix filters the viewer out of the road check when the viewer is a party to the deal (`resources.rs`, `economy.rs`, `food.rs`), and `DiplomacyView::blocked_partners` tells the client, whose own road projection (`crates/client/src/plan.rs`) still sees an open road.
- The refusal also named the wrong unit: with nothing suppliable the upgrade plan falls back to the newest researched form, so a Cuirassier without Coal was told about Machines. The full view and the order check now name the next form (`rules::units::next_upgrade_step`). The AI's compact view keeps the newest form, so its plans do not move.
