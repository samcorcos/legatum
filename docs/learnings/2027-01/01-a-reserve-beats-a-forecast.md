# A fixed reserve beats an exact forecast

The standing purchase (#4768) should never cost the player a soldier, and the screen should say exactly what it will buy. Two versions tried to work out what the next turn would need:

- Right after the orders, with an estimate of the turn's losses. A unit that finished later in the turn cost upkeep, and a gift arrived almost empty.
- At the end of the turn, when that turn's income was known. The next turn's income still had to be forecast, in the engine and again in the app. Reviews kept finding what it missed: interest lost by the purchase, a unit next in the queue, Science turned into Food, the Gold project.

It now buys right after the orders again, but sets aside a reserve that counts no income (`market::upkeep_reserve`): two turns of upkeep with room for new units, and of payments. A change in income can't make it wrong. Interest was the one exception: spending lowers it, and a deal signed the same turn may need it, so the rule rests for Switzerland then. The app reads the same number as the engine. About 200 lines of forecast went.

**Use this when** something automatic spends what other things may need: set aside an amount known at the start of the turn that covers the usual costs, and say which ones it does not cover. When a second review finds another input that a forecast missed, change the rule instead of adding the input.
