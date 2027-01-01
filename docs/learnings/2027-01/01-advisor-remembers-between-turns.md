# The advisor's plan depends on the turns it has already seen (2027-01-01)

`advisor_orders` keeps one advisor from turn to turn, so its plans carry on as a real AI's do. A page that opens a save starts a new advisor. The same view can then get a different plan: in one save, on turn 208, the advisor that had followed the game offered Peace to Sparta, and a new one offered it to an empire that refuses.

A test that looks through several turns in Node and then opens one in the browser must ask a new advisor each time. Asking for another seat first starts a new one (`turnsAhead` in `app/e2e/tour/advisor-treaties.spec.ts`).

A later AI change can make the two agree again on the turn the test picks, so a test like this can pass without being fixed. Rerun it on the commit where it failed.
