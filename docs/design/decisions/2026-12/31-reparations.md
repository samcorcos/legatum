# A Peace can ask for Gold each turn

2026-12-31, Sam ([#4758](https://github.com/samcorcos/legatum/issues/4758)). It adds to [payments for Peace](31-payments-for-peace.md) and changes [the missions that ask for a payment](31-missions-that-ask-for-a-payment.md).

**Sam's words.** "A 100 gold is a lump sum payment. […] It's fine to have some of those, but I think also, there's a long historic precedent of reparations, which would be gold per turn or a strategic resource or something […] it's probably easier to get it across too, because at the conclusion of a war, they might not have enough gold to actually fulfill the mission. But a [gold per] turn is a forward looking change. So that should be achievable."

The numbers and the rules below are the agents' choice. They are easy to change.

**The rule.**

- A Peace that hands back a city can ask for Gold at once, or for Gold each turn for 30 turns: at most 5 a turn for each city handed back, signed or imposed. A Peace asks for one of the two, not both. Either can go with a resource, and then the payment is harsh, as before.
- War between the two sides or the fall of either ends it. What is missing on a turn is not owed later, and both sides are told.
- It is paid after the payer's upkeep and before its ordinary Gold deals, the oldest agreement first. It never takes a treasury below 0, so it cannot make a unit desert. Gold that arrives on a turn pays nobody else on that turn, so the order in which empires are counted changes nothing.
- The first payment comes at the end of the turn after the Peace, because a turn's Gold is counted before its treaties. There are 30 payments.
- The whole promise counts for conquest points: 5 a turn is 150 Gold, 1 point; 7 a turn is 210, 2 points.

**What a rival earns stays private.** The winner may ask for up to the limit whatever the loser earns.

- An empire that offers Gold each turn itself must have the income for it. Accepting what the other side asks has no such check, and neither has an imposed Peace. A refusal there would tell the winner what the loser earns.
- An AI empire's answer never depends on its income either. It weighs the promise by what the cities are worth to it. If it has too little on a turn, it pays what it has.
- The winner's income forecast shows the agreed amount until the first payment, then what came last.

**The AI.** Gold of later turns is worth less than Gold in hand to both sides, because War can end it. It is cheaper to the loser than to the winner by more, so a loser with an empty treasury has something to offer, and a winner takes Gold at once when there is enough of it.

**The missions.**

| Mission | Asked for | Asks for |
| --- | --- | --- |
| Rome 6-1, Win from the richest | 100 Gold | 5 Gold a turn |
| Aztecs 2-2, Leave the king in place | 100 Gold | 5 Gold a turn |
| Germany 5-1, Stay until they pay | 100 Gold | 100 Gold, or 5 Gold a turn |
| Switzerland 3-1, Sell back the Vaud | 100 Gold | 100 Gold, or 5 Gold a turn |
| Byzantium 5-1, Settle for a share | a resource, or 100 Gold if nobody has one | a resource, or 5 Gold a turn if nobody has one |
| Russia 6-2, Bargain over supplies | a resource, or 100 Gold if nobody has one | a resource, or 5 Gold a turn if nobody has one |

- Rome made Carthage pay 200 talents a year for 50 years, and the Aztecs left kings in place who paid tribute, so a yearly payment is the truer one there. France paid Germany, and Bern was paid for the Vaud, in a few large sums, so both forms count.
- The mission is done when the Peace is signed or imposed. The player has done the hard part by then, and waiting 30 turns is not a decision.
- Rome's rival is still the one with the most Gold everyone can see. It no longer needs 100.

**Left out.** Gold for no city handed back: ordinary deals cover it. Making up missed payments.

**Not measured.** Balance. No simulations were run (Sam, 30 December: too much is changing at once).
