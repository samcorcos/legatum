# 2026-12-31: Pricing an order from the start of the turn removes the need to explain it (#4641)

The first world market settled everyone's orders together, so nobody could know the price or the amount before the turn ended. Explaining that took a forecast copied into TypeScript, a price limit, a notice, an alert, an End Turn warning and a "buy the rest" button. The player still misread it.

Pricing each order from the state the turn began with makes it exact, and all of that was deleted (2,300 fewer lines on the branch).

It opens one gap: several empires that trade together each pay a price that ignores the others. The gap between buying and selling has to cover it. With at most 50 units a turn each, eight empires, and a price that doubles every 360 units, they gain at most a factor of 2^(7 × 50 / 360) = 1.96. Buying costs twice what selling pays, so they always lose. Change one of the three numbers and check the other two (`market::tests::empires_that_trade_together_never_gain_gold`).

A rule for any order that several empires give at once: if the result can depend on orders the player can't see, either fix it at the start of the turn or expect to pay for that in screens.
