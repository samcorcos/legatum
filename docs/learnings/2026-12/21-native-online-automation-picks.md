# Online Ready must add the automation picks (2026-12-21, #2363)

The core never chooses a build for an automated city: the client adds the picks at submit time (the web's
`toggleReady` in `app/src/store.ts`, the native End turn's `orders_with_automation()` and `explore_orders()`).
`plan.rs` leaves an automated city out of the decision list, so a native online seat that sent its bare plan at
Ready left the city idle with no prompt.

Fix: `ClientSession::online_ready` computes the submit list (since #2362 `orders_to_submit()`, shared with End turn) and keeps
it with the plan it was made from (`RemoteTurn.submit`); `remote_plan()` sends it while the plan is unchanged, and
any later edit sends the bare plan and clears Ready as before. Test: `an_automated_city_chooses_its_build_at_ready`
in `crates/native/tests/online.rs`.

Rule: every native submit path (local End turn, online Ready) adds what the web adds at Ready. The same review found
that a new turn from the host must clear what End turn clears (`economy.page`, the unit orders' state).

The same holds for anything that asks the engine (2026-12-22, round 6): `with_game` finds no game for an online seat
and returns an error that the callers turn into None, so the ranged strip and the Declare War page showed no odds and
deal prices read "Would not accept". Forecasts now go to the host (`ForecastAsk`: unit, target, melee or ranged, the
War declarations queued this turn; `pending_wars` on the wire, as `app/src/remote.ts`); an offer to an AI empire
is a blocked row, with "No live price in online games." under the offers' heading (its own state, so the price tag does not read as a refusal). Online pre-checks cannot refuse (the host validates after the edit),
so `remote_validation` drops the orders the host refused from the plan. Tests host a staged save
(`Host { save }`, the web's `fromSave` path): note `GameSetup::standard` puts the two humans on one team, so a test
fight is against an AI empire (player 2).

Answers pair with the lists sent oldest first, so a connection drop that loses an answer shifts every later pairing:
edit L, L2, back to L, and L2's error indexes would drop a valid order from L (2026-12-22, round 7). A drop now forgets
what is still owed (`RemoteTurn::reconnected`: lists being validated, errors, forecasts asked), and the rejoin's
resync sends the plan again.
