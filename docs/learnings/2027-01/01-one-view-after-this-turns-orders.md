## 2027-01-01: Read this turn's mission orders from one laid view

- The review of #5028 found four faults with one cause. The purchase forecast, the other cities' build lists, the Royal Tomb's yields and the advisor each read the view as the turn began, and only the city panel applied the mission order.
- `missionsLaid` now returns the whole view after this turn's mission orders: missions, actions, tomb work, and every city's options and builds. A laid view answers for itself, so passing one on is safe, and `standingView` gives the original. Code that needs what the turn began with (materials already set aside, what a mission `was`) asks for that by name.
- A landmark that takes the place of a build leaves that build's queue as an order just before its own. The engine applies both in turn, the turn's list shows only the last, and cancelling the mission goes back to it, also after a reload. Comparing the two queues says what was replaced, so later edits are kept.
- Test a cancel with a queue that is full, and with an edit made between the order and the cancel.
