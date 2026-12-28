# iPhone: a unit's promotion is a decision (2026-12-26)

- The iPhone's list of decisions left out land and sea units' promotions, so a sleeping or held veteran's promotion showed only
  when the player happened to select it. A unit held in a captured city never needs orders and a map tap skips it, so
  only the Units list led there.
- `Decision::Promotion` (`crates/client/src/plan.rs`) now asks for it, as the web's `promotion` kind does. An
  aircraft's promotion stays an `Air` decision.
- `pending_decisions` lists a unit twice when it can be promoted and needs orders, to match the web's list. The native
  session's `decisions` drops the second one, because its count is the number of rows, as on the web's This turn.
- Any new `Decision` kind comes before or after the units on purpose: the session's Next sweeps units only while a
  unit is first in the list.
