# An online guest asks the host which aircraft a raze destroys

2026-12-25. The raze confirm lists the aircraft that would burn. A guest has only its view, so the engine used to hold a
second copy of the turn's rules (about 480 lines) that worked from a view. That copy is gone: the guest sends its orders in
`raze_aircraft` and the host answers from the real game (`rules::cities::projected_raze_lost_aircraft`).

- The answer is not there when the confirm opens. `razeLosses` keeps "not known" (null) apart from "none" (0): while it
  waits, and with an older host, the confirm says "any aircraft still based there".
- Running a projection on the real game for a guest can leak. The function now answers only for a city the asking player
  owns; before, a rival city on its last raze turn would have named the rival's aircraft.
