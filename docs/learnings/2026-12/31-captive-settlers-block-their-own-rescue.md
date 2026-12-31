## 2026-12-31: The AI could not walk onto a tile it wanted because of what stood there

From tracing why a captured Settler stood near Munich for 148 turns (#4470).

- **Cause 1:** `free_tile_for` closes every tile with a hostile unit on it, and a captive Settler counts. The camp pass asked for a route onto the camp, so it was refused exactly when the AI could see the captive. While fog hid the captive the same unit walked towards the camp, so it stepped back and forth for about 30 turns.
- **Cause 2, the larger one:** the camp pass only looked at camps. Of 188 turns when an idle unit could safely have fetched a captive (64 Hard games), 156 were for a captive with no camp under it. With no camp on the map, a captive stands still until another appears.
- **Reading the code gave a plausible wrong cause** ("camps come too late in the order"). A fix that passed its own test changed one of the first 16 games. Count the behaviour in full games before believing a unit test.
- To walk onto a tile held by a lone hostile civilian, use `reaches_this_turn`, or stage beside it with `campaign_staging_spot`. `campaign_approach` always refuses it.
