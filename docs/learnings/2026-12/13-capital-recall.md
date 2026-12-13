# A stable site can still produce alternating orders

In [#1716](https://github.com/samcorcos/legatum/issues/1716), compare Celtic Settler 295 before and after the capital guard at turns 215–217. The historical planner at 55b6789 chose (20,20) each time. Once the truce expired, Rifleman 159 at (5,25) put the ungarrisoned capital (11,25) under pressure. No escort was available. The guard recalled the unexposed Settler from (14,25) but let it leave again from home. Disabling the capitals objective in the diagnostic planner removed the override.

Replay recorded orders to reconstruct each view. All 241 state hashes matched. Regenerated rival orders differed on 129 of 1,069 seat-turns, but this unit matched on all 25 turns from 214 through 238. The arrival estimate at turn 216 missed the Railway bonus and predicted (12,26). Both that tile and the actual stop were inside the four-hex recall radius.

Check the next turn's recall condition before dispatch. Waiting can delay expansion under sustained pressure. Preserve nearby founding orders, city refuges and retreats, and check that a garrison or a departing rival frees the Settler.
