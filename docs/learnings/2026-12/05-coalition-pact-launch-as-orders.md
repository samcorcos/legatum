# The coalition pact launches by adding ordinary declarations (2026-12-05)

The coalition pact (rules 97, `crates/core/src/diplomacy/pact.rs`) launches at the start of
`resolve_turn` by adding a `DeclareWar` to each member's first living player's orders, before the
surprise-war step. Every existing rule then applies unchanged: truces refuse it, a declaration on
an ally is impossible (allies can't be members), defensive allies join at once, calls to arms go
out, and the AI's war logic sees an ordinary war. A bespoke "set every member at War" path would
have had to re-implement all of that.

Two consequences worth knowing:

- A member whose own orders that turn already name the target (a Peace offer, its own declaration)
  keeps them and gets no added declaration, so validation never sees two diplomatic orders toward
  one team. If it is then not at War at the end of the turn, it leaves the pact.
- The pact's target is the race panel strip's target (close to winning, else a 3 VP lead on a
  10-VP race), not the older `coalition::target_state` warning (80% progress and a margin). Using
  the warning's target would have let the strip offer Join against a team the engine refuses.

Wasm tapes keep an allow-list of order kinds (`crates/wasm/src/tape.rs` and
`app/src/orderDecoding.ts`): a new `Order` variant must be added to both, or AI tapes that
contain it replay as a different game ("dropped unknown tape order kind").

Measured (440 paired all-Hard seeds, `docs/sim-results/2026-12-05-coalition-pact.md`): VP holds were broken a little less
often with the pact on (24.3% vs 28.1%, within noise). The Hold trigger adds a declaration only for members still at
Peace, so members already at War when the hold starts add no new pressure; check this first if holds get harder to break.

Launch edge cases (peer review): the launch reads this turn's orders, not only the relations. A leader's surprise War on a
member must fire the defensive trigger in the same resolution (the declaration is in the orders, not yet in the
relations); a valid Leave must drop the member before strength and declarations are worked out; and a member that
cannot declare now (truce, Peace guarantee, Alliance with the target) must not count, or the pact "launches" with no War
and reports one.
