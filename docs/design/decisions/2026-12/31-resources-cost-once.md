# 2026-12-31: Resources cost once, and the market always fills at the price shown (#4641)

Changes [stockpiles](30-stockpiles.md) and [the world market](30-world-market.md). It comes from the maintainer's Germany game of 2026-12-30.

**Why.** He gave up on that game partly because of the resource rules. The replay agrees with him:

- His empire made 3,967 Niter, and his buildings used 48.
- Three games between AI empires had the same surplus by turn 160: 1,220 to 2,962 Niter and 2,478 to 2,997 Coal.
- His buildings used Iron and Niter every turn, and a setting controlled how much they left. He called the setting "unnecessary complexity".
- To buy 10 Iron he had to choose the most Gold he would pay, and could still get fewer.

**Decided by the maintainer:**

- **A deposit gives 1 a turn once improved, and nothing before,** "because that is also how civilization does it". Germany keeps double.
- **Costs differ.** 10 for early units, 20 to 30 for later ones, 50 or more for the buildings that make goods.
- **A Forge, Munitions Works, Factory or Chip Fab costs its materials once** and then makes goods for free, for good. The price must be "high enough up front to make it feel reasonable".
- **The setting for what buildings leave alone is gone.**
- **The market shows one price and always fills the order.**
- **There is a limit per turn on buying and on selling a material:** "whatever is the largest amount that you would need to do a thing". That is 50.
- **The gap between buying and selling is wide enough that allies can't make Gold by trading together:** "you would still be net less money".

**Chosen while building (he has not ruled on these):**

| What | Choice | Why |
| --- | --- | --- |
| Units | 10 up to the Renaissance, 20 in the Industrial and Machine Ages, 30 later | His ranges, by era |
| Buildings | Forge 50 Iron; Munitions Works 50 Niter; Factory 50 Steel and 50 Coal; Chip Fab 50 Silicon and 30 Machines; Fertilizer Works 30 Niter | A Chip Fab's Machines cost as much as one late unit. Factories burn the Coal because an empire builds one in most cities. As part of a Munitions Works, which an empire builds once or twice, Coal piled up while Niter ran short |
| What they make each turn | Forge 1 Steel, Munitions Works 2 Munitions, Factory 1 Machines, Chip Fab 2 Microchips | As before |
| Oil | Tanks and aircraft also cost 10 Oil | Factories used to burn it. Without this nothing would need it |
| Nuclear Fission | 1 more Microchips a turn from each Chip Fab | It used to save Oil that Chip Fabs no longer use |
| Steam Power | 1 more Iron from each improved deposit (Germany 2) | Half of before, like the deposits |
| Upgrades | The difference between the two units' costs | An upgrade never costs more than building the new unit |
| Recursive AI again | 30 Microchips | The price of one late weapon |
| Market prices | You pay 150% of the middle price and get 75%. The price doubles for every 360 units bought, instead of 60 | With the limit of 50 a turn, up to eight empires trading together can't gain Gold |
| When you pay | A purchase is paid when the turn's other purchases are, and the goods arrive at the end of the turn | The Gold you see is the Gold you pay |

At the starting price 50 Iron costs 315 Gold and sells for 143.

**What the price is based on.** Each order is priced from where the market stood when the turn began, plus the move that order alone causes. Everyone's trades move the price together at the end of the turn. So no other empire can change what you pay this turn.

**Left as it was.** The number of deposits on the map. The maintainer floated about half as many. The new yields and costs remove most of the surplus without that, so the deposits stay until he says otherwise. This is the average stockpile of an empire at turn 200, from [1,600 paired games](https://github.com/samcorcos/legatum/actions/runs/52952867981) between six Hard AIs:

| Held at turn 200 | Before | After |
| --- | --- | --- |
| Niter | 412 | 40 |
| Coal | 623 | 169 |
| Iron | 297 | 84 |
| Oil | 160 | 56 |

Games last about as long as before (median 265 turns, now 267). The gap between the best and worst faction is still well over the target of 1.5 times, but no wider: Sparta wins 28.3% and Switzerland 8.9%, where the extremes were Egypt at 22.8% and Switzerland at 6.7%. Sparta gained most (20.3% to 28.3%). Egypt (22.8% to 18.7%) and India (18.2% to 14.6%) lost most. The other changes are small enough to be chance, the Inca's rise included (12.9% to 16.4%). These games include payments for Peace and the end of city upkeep. An [earlier run](https://github.com/samcorcos/legatum/actions/runs/52940241605) from before both gave the same stockpiles.

**Beside [payments for Peace](31-payments-for-peace.md)** (#4506), which landed while this was being built:

- What a Peace takes from stock this turn can't be sold or spent, as before.
- Sales now leave the stockpile before the turn's deals. So goods an empire receives in a deal or a Peace can be sold from the next turn, not at once.
- [Missions that ask for a resource](31-missions-that-ask-for-a-payment.md) (#4507) ask for the one you are furthest short of for something you could build now, which can be the 50 for a works. They ask only a rival whose improved deposits you have seen, for up to 4 a turn. A deposit now gives 1, so that takes four, or two of Germany's.
- A payment each turn is still at most 4 for each city handed back, and at most what the payer's deposits give. Deposits give less now, so payments each turn are usually smaller.

**A consequence.** Once an empire has built what it wants, more Iron, Niter, Coal and Silicon are only worth selling. Oil and the goods keep their use, because units cost them.
