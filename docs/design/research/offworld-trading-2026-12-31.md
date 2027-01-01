# What makes Offworld Trading Company fun, and what Legatum should take from it (2026-12-31)

Asked for by the maintainer (#4768): "What is it that makes off-world trading company fun", as we did for Factorio, and how to combine the best simple mechanics of several games without overcomplicating them. Sources are its designer's notes, reviews and player threads. The recommendations at the end are the agent's and are not built yet.

## Why it is fun

1. **Buying low and selling high can pay.** Offworld first copied Age of Kings, where buying cost twice as much as selling paid. Its designer, Soren Johnson, says that rule made the market in Age of Kings "an interesting but inessential part of the whole". Worried that players did not use Offworld's market enough, the team "collapsed the buy and sell price into a single value; the results were immediate and positive as players started taking advantage of buying low and selling high" ([designer's notes 2](https://www.designer-notes.com/otc-designer-notes-2-free-markets/)). In his later, turn-based game Old World, he did the opposite on purpose: a buying price about twice the selling price, to discourage trading ([quoted here](https://forums.civfanatics.com/threads/soren-johnsons-designer-notes-about-yields.672727/)).
2. **Other players move the prices.** "You have to watch what other factions overproduce, then exploit them" ([PC Gamer](https://www.pcgamer.com/offworld-trading-company-review)). Selling a lot can ruin a rival who lives on that price. Trade is a way to compete.
3. **The game does the routine work.** "The game automates the right things, making every move that you do implement of strategic value" ([a Civ player's first impressions](https://www.stardock.com/games/article/461371/first-impressions-of-a-long-time-civ-player)).
4. **Every game asks a new question.** Deposits and prices differ, so last game's plan does not work again.

## What confused its players

From [a thread by a player teaching others](https://www.stardock.com/games/article/477527/improve-communication-of-unique-concepts-to-new-players-founding-hints):

- The lessons showed which buttons to press but not why. New players built a full supply chain and ignored the market.
- A high price did not say why it was high. Was there a shortage, or was somebody hoarding?
- Some use of materials was hidden, so stocks fell for no visible reason.

Players also asked for [price limits on automatic trades](https://www.stardock.com/games/article/483980/price-based-trading-stockpiling-options-ui-features).

## What does not carry over

Offworld runs in real time, and part of its excitement is reacting first. Our turns are simultaneous, so that part is lost. What can replace it is planning ahead: a rival's Iron runs out in 8 turns, so buy Iron now. That is our judgement, not something its players reported.

## What Legatum should do

Our market buys at 150% of the price and sells at 75%. That is the 2 to 1 ratio of Age of Kings, which Offworld tried first and dropped.

1. **Narrow the gap** to about 115% and 85%, and test it. By our arithmetic that still stops up to four empires from making Gold by trading in a circle. The market itself stays natural: no price is moved by a rule.
2. **Say who moved the price, and why.** A News tab lists public trades: "Rome bought 60 Iron. Iron rose from 5 to 7 Gold."
3. **One order per material** that buys while the price is low enough, and one that sells while it is high enough.
4. **Fewer numbers.** By default a material shows three: what you have, the change each turn, and the price. The price history and the automatic order appear when you open that material.
5. **Teach it when it matters, with the reason.** The first time a build waits for a material, the advisor points at that material and says what buying the rest costs. The first time a material piles up, it suggests selling. The first time a deposit runs low, it suggests the automatic order. One idea at a time.

## The best simple mechanic from each game

| Game | What is fun about it | Legatum today | Next |
| --- | --- | --- | --- |
| Civilization | Founding cities and watching your colour spread over the map | Built | The Empire view, already decided |
| Europa Universalis | Running an empire among rivals: claims, treaties, coalitions | Built in part: limited wars, the negotiating table, coalitions | The diplomacy work (#3937) |
| Factorio | Goods made from other goods, by works that run themselves | Being built: works that turn combinations into goods | Later technologies raise output and empty the ground sooner |
| Offworld Trading Company | A market your rivals move | A market exists, but rarely pays | The five steps above |
| Combat | Seeing the result before you commit | Built: battles have no dice and show a forecast | Nothing new needed for this |

**They join into one loop through the deposits.** A deposit gives materials, works turn them into goods, and goods build the army and the later eras. When the deposit empties, you must settle, trade, make a deal or fight for the next one. Each game's mechanic answers the same question, so none needs its own resource, screen or set of rules.

**The test for adding anything:** it must offer another answer to that question. If it only adds a number to manage, leave it out.
