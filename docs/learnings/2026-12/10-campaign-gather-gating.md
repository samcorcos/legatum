# Campaigns: rewarding a gathered army beats making it wait (2026-12-10)

For player campaigns (#1431, rules 131) the HOI4-style "planning bonus" was first built as a gate: members held back until the whole army was within 3 tiles of the city, then struck. In `combat_lab --campaign-compare` (144 flat battles at 2x or more) every gated form lost to the ungated Hard planner: waiting to gather 86.8% capture and 0.68 units lost (planner 91.7%, 0.41); waiting on the outer ring 89.6%, 0.66; waiting only near stragglers 88.2%, 0.67. Waiting gives the defender free turns of city fire and lets it reposition. The shipped version keeps the planner as it is and only rewards an army that has gathered (+25% base strength on attacks for its first 2 turns of fighting): 93.1% capture, 0.37 lost; below 2x 48.6% capture (44.1% without). Lesson: when a delegated army should "arrive together", reward the arrival rather than forcing the wait.

Also: the lab's campaign members must join through `legatum_core::campaigns::apply`, or the core never sets `Unit.prepared` and the bonus silently does nothing.

The stall limit (`STALL_TURNS` = 2 turns at the city without harming it) is a first guess, not a measured value; tune it once real campaign games exist.

Cross-model review caught three edges in the first core cut: a unit's cached `prepared` flag followed it into a different campaign (now cleared whenever the target changes), validation accepted a city id on unexplored land and named it in the refusal (now explored land only, refusals name nothing), and an assault turn went uncounted when the only attacking member died (now counted from the campaign's joined list, which a unit leaves when it switches or quits, so an attack counts only for the campaign it was fought for). The lab numbers did not move.

Player forecasts preview the player's own order, and any such order takes a member out of its campaign before combat, so a forecast that read the unit's `prepared` flag promised a bonus the attack would not get. The WASM `forecast_view` now clears `prepared` on the viewer's units; the army card is where the player sees the bonus.
