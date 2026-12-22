# A native screen written before online play misses the online seat (2026-12-22, #2362)

Merging online games (#2363) into the aircraft and campaign screens gave three small text conflicts and three silent
breaks that compiled: an online Ready sent no campaign orders, a strike's forecast asked the phone's own game (an
online seat holds none), and a new turn from the host left an aircraft's aim open.

- **One submit path.** `ClientSession::orders_to_submit` builds what goes in at the end of a turn (automation picks,
  exploring steps, campaign orders) for both End turn and online Ready. Add the next kind of automatic order there.
- **No answer yet is not "no strike".** The host's forecast arrives a moment after the page. `forecast_pending` tells
  the two apart, so the page says "Working out the damage…" instead of "No strike possible". Everything derived from a
  missing forecast needs the same care: the aim bar read a missing interception as "It can't hit back", and rows
  sorted by an unknown damage moved the pre-chosen Strike to another target as answers landed.
- **A redraw is a request too.** The app sends `snapshot` when the host answers, and every request cleared the notice,
  so a refusal vanished before it was drawn. Test through `call`, not `snapshot()`.
- **What to grep after such a merge:** new `with_game` calls, and every line `end_turn` clears that `remote_view` does
  not.

Tests: `a_guests_campaign_acts_at_ready_and_keeps_an_explicit_order` and
`a_guests_aircraft_gets_the_hosts_forecast_and_a_new_turn_ends_its_aim` in `crates/native/tests/online.rs`.
