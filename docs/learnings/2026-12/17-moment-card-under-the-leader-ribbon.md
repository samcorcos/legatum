# A moment card moves under the leader ribbon; measure layout boxes, not the animated card (#2167)

**Date:** 2026-12-17

- The old desktop layout reserves `--race-width` (320 px; 352 px from 1360 px wide with a mouse) plus 32 px on the right for the moment lane, but the leader ribbon is as wide as its portraits: 497 px with eight empires. At 1000x600 the lane is x 352–648 and the ribbon starts at x 487, so a card covered three portraits. At 1440x900 it still overlapped by 32 px. Only about 135 px is free beside the ribbon at 1000 px, so the card cannot go next to it: it goes under it.
- `MomentLane` now measures the ribbon and sets `--moment-lane-drop` (`celebrate/laneDrop.ts`). The drop is 0 unless the card would cover the ribbon, so a 2-empire game looks as before. `--moment-lane-height` includes the drop, so the report and the left dock still start below the card.
- Gotcha: `getBoundingClientRect()` on the card includes its entrance animation (`moment-arrive` moves it 6 px), so the first measure came out 6 px short. Measure the lane's rectangle (not animated) with the card's `offsetLeft` and `offsetWidth`.
- The desktop-native frame (`?desk=1`) has no ribbon over the map, so nothing changes there.
- To stage this, load the committed 8-empire save (`e2e/lateRaceSave.ts`) and call `lossesOverOpenGame()` from `test/celebrationFixture.ts`. A setup built by adding players to `standardSetup` is refused by the engine.
- `e2e/losses.spec.ts` "the story card waits for the fights" failed on 3 cold runs right after source edits and then passed 12 times in a row (and 8 of 8 on `master`): it races the dev server's first load, as its own comment says.
- Not fixed here: the turn report uses the same column (x 352–648 at 1000 px) and still covers three portraits in the 8-empire save. It needs the same measured drop (noted on #2167).
