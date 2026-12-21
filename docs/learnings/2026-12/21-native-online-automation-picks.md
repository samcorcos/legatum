# Online Ready must add the automation picks (2026-12-21, #2363)

The core never chooses a build for an automated city: the client adds the picks at submit time (the web's
`toggleReady` in `app/src/store.ts`, the native End turn's `orders_with_automation()` and `explore_orders()`).
`plan.rs` leaves an automated city out of the decision list, so a native online seat that sent its bare plan at
Ready left the city idle with no prompt.

Fix: `ClientSession::online_ready` computes the submit list (`explore_orders(orders_with_automation())`) and keeps
it with the plan it was made from (`RemoteTurn.submit`); `remote_plan()` sends it while the plan is unchanged, and
any later edit sends the bare plan and clears Ready as before. Test: `an_automated_city_chooses_its_build_at_ready`
in `crates/native/tests/online.rs`.

Rule: every native submit path (local End turn, online Ready) adds what the web adds at Ready. The same review found
that a new turn from the host must clear what End turn clears (`economy.page`, the unit orders' state).
