# 2027-01-01: what ten nightly browser failures were (#5119)

Three were faults in the game, and a test that passes on a fast computer hid two of them:

- **A time limit on "did this click cause it?"** The city panel kept the build cards in place only if the redraw came within 250 ms of the click. On a slow computer it came later and the cards jumped 135 px. A `setTimeout` set at the click can't run before the click's own redraw, so it clears old state safely. Comparing clock times doesn't.
- **The advisor's card jumped twice when the map moved late.** A new card stays hidden until its place stops changing. A speech bubble that has to become a card counts as a new card too.
- **Room was made for a city's name on the wrong side.** Zoomed out, a name keeps the side it had (#5074), but `bannerReach` measured the city as if the name were always on the right. Anything that measures a banner has to read the same kept sides, and must not write to them.

To reproduce a timing failure, slow the browser's processor: send `Emulation.setCPUThrottlingRate` with a rate of 3 to 6 through a CDP session, then run the test with `--repeat-each`. A 250 ms limit that failed about once a night failed in half the runs at rate 6.

Three common races in the tests themselves:

- The autosave is written after the new turn is drawn. Wait for that turn's save before reading it.
- A dialog slides up as it opens. Wait for its animations before measuring it.
- The first Escape from a focused button only goes back to the map. Focus the map first when Escape should clear the selection.
