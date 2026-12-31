## 2026-12-31: The AI could not walk onto a tile it wanted because of what stood there

From tracing why a captured Settler stood near Munich for 148 turns (#4470).

- **Cause 1:** `free_tile_for` closes every tile with a hostile unit on it, and a captive Settler counts. The camp pass asked for a route onto the camp, so it was refused exactly when the AI could see the captive. While fog hid the captive the same unit walked towards the camp, so it stepped back and forth for about 30 turns.
- **Cause 2:** the camp pass only looked at camps. With no camp on the map, a captive stands still until another appears, and most missed chances were for captives like that.
- **Cause 3:** the camp pass runs after nearly every other military pass. A unit sent towards a captive one turn was given another job the next, mostly by the campaign pass, which also orders soldiers it has not committed. A job that takes several turns needs a place in the order where its unit is still free every turn.
- **Two fixes passed their unit tests and changed little in full games.** The first handled camps only. The second also handled other captives but still ran last, and its good first numbers came from taking soldiers committed to campaigns. Count the behaviour in full games, by a measure that does not depend on the version, and log which pass gives each real order.
- To walk onto a tile held by a lone hostile civilian, use `reaches_this_turn`, or stage beside it with `campaign_staging_spot`. `campaign_approach` always refuses it.
