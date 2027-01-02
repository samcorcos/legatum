# A browser test's second click comes late on a slow page

Date: 2027-01-02
Issue: #5310.

- "A second click a little to the side on Offer Peace never ends the turn behind it" failed on a busy machine, and the game was right. With the page slowed 20 times (`Emulation.setCPUThrottlingRate`), the test's "60 ms" second press was made 1.5 to 2 s after the first, and over 250 ms after the map could be seen, so `guard.ts` let it end the turn. In 33 measured runs no press below 250 ms ended it, and really quick presses never did, even at 30 times slower.
- `page.mouse` waits for the page to handle each event, and `page.waitForTimeout` waits for a busy page too; leaving out `await` does not help. On a page busy for 1.5 s, only `Input.dispatchMouseEvent` sent through a CDP session, with Node's `setTimeout` between the presses, kept a 150 ms gap. See `negotiating-table.spec.ts::pressTwice`.
- A test about quick presses should read the gap from the events' own `timeStamp`, and judge only a press that was quick.
- Opening the same saved game twice in one test needs its storage cleared in between: the orders are saved too.
