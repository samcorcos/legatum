# A reason added to a price must fit the narrowest place that prints it (2026-12-23)

Alliance prices gained "(none for now: one of you is at War with the Germans)". It fitted Diplomacy, Quick deals and the phone, but on the Alliance moment card at 1000x600 the line grew from one row to three and was cut above Continue, with no sign that it scrolled. The unit tests passed.

- Check the longest text in every place that shares the wording, at 1000x600. For the moment card, `.moment-body` must have `scrollHeight <= clientHeight`.
- Stage the usual late game, not the smallest fixture: with 8 empires the leader ribbon pushes the card down, and with several cities the price is longer. A two-empire, one-city fixture passed while the real case was still cut.
- The card's heading was part of the cause: crests beside the title broke "Germany" mid-word over four lines. On short windows they now sit above it.
- A moment card shows only what is paid now ("No upkeep for now"). The reason belongs where the player decides.
- A waiver that can lapse says "for now", never "while X", unless X is the whole condition. This one also ends when the rival falls back from winning, with the War still on.
