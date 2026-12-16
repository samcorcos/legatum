# A diplomacy change may lengthen games, as long as they stay in the 250 to 300 turn range

**Date:** 2026-12-16

**Decision:** Longer games are not by themselves a reason to reject a diplomacy system change. The target is 250 to 300 turns, so a change that keeps games in the 250 range passes. The limit is the range, not "no longer than today".

**Why:** The first benchmark of `settle_for_runaway` (#2075) cut dead time by about 5 turns and lengthened games by about 4 (mean 255.3 to 259.2). The pass rule written before the run listed "longer games" as a limit, so the gene failed it. The maintainer: "lengthens games is fine. 250-300 turns is the target, so staying in the 250 range is fine."

**Supersedes:** the "longer games" limit in the measure adopted on 2026-12-16 (`16-alliances-balance-of-power.md`, PR #2049), which now reads: game length leaves the 250 to 300 turn range.

**Issue/PR:** #2071, #2075
