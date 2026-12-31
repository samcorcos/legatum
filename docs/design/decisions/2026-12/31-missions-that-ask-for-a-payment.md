# 2026-12-31: Some missions of conquest end with a payment, not a city

Issue [#4507](https://github.com/samcorcos/legatum/issues/4507). The payment itself is the one of `31-payments-for-peace.md` (issue [#4506](https://github.com/samcorcos/legatum/issues/4506)). Which rivals count and what "nearest" means: `31-missions-stay-as-declared.md`.

**What the maintainer said**

- On missions of conquest: "We should still have some of those, but they don't need to be all of them."
- He asked for missions with a limited aim, such as a war for Oil that you are short of.

**Decided**

1. **Six missions ask for a payment** (`Concession`), and two others end in giving a city back or in a march home. Each fits how a real war ended.

| Mission | Was | Is |
| --- | --- | --- |
| Byzantium 5-1, Settle for a share | hold a lost city, raid | a resource |
| Russia 6-2, Bargain over supplies | march home from a capital | a resource, a road |
| Germany 5-1, Stay until they pay | take a city on a river, a road | Gold, a road |
| Switzerland 3-1, Sell back the Vaud | hold a city by the mountains, Walls | Gold, Walls |
| Aztecs 2-2, Leave the king in place | give a city back, camp | Gold, camp |
| Rome 6-1, Win from the richest | take a city | Gold from the richest, a friend |
| Germany 2-1, Take the straits castle | take a port, a friend | give the port back, a friend |
| Mongols 2-2, Seize the craftsmen | take the largest city | then bring the unit home |

2. **The rival and the payment follow the game until you begin, then stay.** This is the rule for named cities.
3. **A resource mission asks for what you lack most**, from the nearest rival that can supply it, at up to 4 a turn. If you lack nothing, it asks for 100 Gold, so the mission is never shut only because you are well supplied.
4. **The first delivery finishes it.** Waiting 30 turns would not be a decision. A lump does not count for a resource mission: the aim is a supply, and a lump is a plain sale.
5. **The payer must have been fought and a city of its own given back in the same Peace.** A trade between friends is not a limited war.
6. **A Peace that falls short does not end the mission.** Only a rival that can never pay does.
7. **One Peace pays one mission.** All it gives back counts for the mission begun first, whether that one asks for the payment, for a city returned, or for its victor to march home. Otherwise two towns, or one town and a march, would score twice for one bargain. A city kept by law in the same Peace is not part of this: it was not given back.

**What an AI rival will pay.** A payer gives at most 75% of what the cities it gets back are worth, at 20 Gold for a point (`payment.rs`). One small town just stormed is worth about 11 points, or 165 Gold, so 100 Gold is within reach with one town. Four of a resource each turn costs the payer about 240 Gold between equals and 420 when the rival it pays is much stronger. That takes two or three towns given back, or an imposed Peace. The rate stays at 4, because it is what one city can bring under the rules of Peace. The AI on the mission keeps taking the rival's cities until they are worth it.

*(Edited 31 December 2026: Rome and the Aztecs now ask for 5 Gold a turn, Germany and Switzerland for either form, and Byzantium and Russia for 5 Gold a turn when nobody has a resource: [reparations](31-reparations.md).)*

**Left out:** Athens and Egypt (the changes cost more than they brought), a payment in chapter 7 (one of that pair must stay open to everyone), and a lump of a resource.

**Not measured:** balance. No simulations were run (maintainer, 2026-12-30: too much is changing at once).
