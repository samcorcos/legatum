# A Peace can take Gold and goods instead of cities

2026-12-31, Sam ([#4506](https://github.com/samcorcos/legatum/issues/4506)).

**Sam's words.**

- "it should be reasonable to go to war with somebody, fight them, beat them, and then not take any of their cities"
- "I'm going to give you all your cities back, but instead I want some gold, and I want your coal. And that should have a much less, much less of an impact on a coalition forming against you."
- "I would say it has less to a coalition. […] the incredibly harsh piece that France imposed upon Germany after World War I did spur a lot of resentment […] is just way less of a penalty. Um, because it snowballs less than taking their cities."
- "in EU4, there's a war score, and, like, a city costs a certain amount of score, and, um, that can just be implicit with how the AI works."
- "I want to keep this one city, and I want to get four coal, and I might lock those in somehow in the UI, and then say, what else can I get for this? And then it can fill in the rest. […] Yes, the AI should play this way too."
- "if you're in 1st place, everyone should interpret your moves as more aggressive. And if you're way behind, people like just don't really care. […] unless taking that next player pushes them into like 2nd place out of nowhere. […] It might make sense to also do it in terms of the one who the terms are being imposed upon, but probably not, because that's not what causes a coalition. […] how far ahead are they? And how will those terms be interpreted?"
- "You can do lump sum or per turn. […] let's just make it the default 30 turns kind of like it is in sieve. […] 10 turns from now […] they could go to war and they don't have to pay that anymore. So it's a risk. You can usually get more in total, but only if that piece can actually hold and you can enforce it."
- "you can't demand four coal per turn. when the coal is in the city that you just took. You would have to do it as a lump sum. They can only offer a per turn that they can support. […] ask for four, they have four, they're using two […] then it just comes from their stockpile […] they shouldn't be able to build anything new with that coal. […] if that runs out, then the other person just doesn't get the coal. And they would have to get some sort of a warning"
- "The UI just needs to be really clean on this. I would actually recommend having […] at least 3 different variants of this, and then iterate on it until you have a consensus on what the best option is."

**Decided.**

- A Peace that hands back at least one city can also take a payment from its owner: Gold at once, and one strategic resource, at once or each turn for 30 turns.
- A payment brings conquest points, far fewer than a city: 1, or 2 for a harsh one (more than 200 Gold, 3 or more a turn, more than 20 at once, or Gold and a resource together). A city brings 4 and the line is 12.
- Everything a team gains in a turn is weighed once, by where it stands after the Peace: Power, army and number of cities beside the average team it knows, the three counted the same. The strongest team's conquests count up to 150%, the weakest's down to 25%. What it earned before never changes.
- A payment each turn is limited by 4 for each city handed back and by the output both sides can see in the land the payer keeps. It comes before new builds. What falls short is not owed later, and both sides are told. War between the two sides ends it, and the ordinary 10-turn truce is the only protection.
- An imposed Peace takes at most 100 Gold for each city handed back and half of the payer's Gold, or 40 of a resource for each city at once.
- The AI plays by the same rules, as winner and loser. There is no war score to see: it is how the AI weighs terms.
- A player can lock some of the terms and ask what else the other side would give.

**The peace table.** Sam asked for several layouts, improved until the reviewers agreed on one. Three were drawn and judged by three reviewers from different model families, and all three chose this one ([specification](https://github.com/samcorcos/legatum/issues/4506#issuecomment-8243457960)).

- It opens with every city you hold given back. Before, it opened with all of them kept. Keeping a city is now a choice, so nobody crosses the coalition line by opening the table. Opened from one city, it starts with that city kept.
- There is one list of cities with a two-part switch on each row (Keep or Give back). It replaces the "You give" and "You get" lists on this table only: trades and treaties keep them.
- The ready-made treaties are now text buttons beside the list's heading: "Keep all", "Give all back" and, when they hold cities of yours, "Get yours back".
- Below the list, always in view: the payment with a lock on each part, the coalition risk as a sum and a bar, and their answer with the buttons.
- With a team of two on the other side, the table names who pays whom. A payment never moves to another empire by itself: the player chooses, and that starts a new payment.
- "What else can I get in payment?" never changes a city or a locked amount, and stops below the coalition line.

**Beside the [world market](30-world-market.md)**, which landed while this was being built. Decided by the agents; Sam has not reviewed it.

- The market sells only what a payment leaves in stock that turn, standing sales included.
- A payment is one of the five raw resources, never Steel, Munitions, Machines or Microchips. The limit for each turn comes from deposits, and goods have none.
- Goods an empire receives and sells on in the same turn don't count against what it owes: its own stock from before still pays. Goods it buys that turn keep their room in the store ahead of a payment.
- The AI weighs a payment by what it would use the goods for, not by the market's price. That price holds for one turn's trade, and a payment can run for 30.

**Reading their offer.** [An incoming offer shows only its own terms](31-offer-shows-only-its-terms.md) (#4611) applies here too. Before **Change terms**, each occupied city shows its outcome as text ("Comes home", "They keep it") and only the payment they ask for is listed. The switches, the resources to choose from and the free cities you could ask for appear after it. Decided by the agents while merging the two.

**When Constantinople falls** ([decision](30-constantinople-is-no-free-lunch.md)), which landed while this was being built. Decided by the agents, to keep its rule that the fall costs what a Peace would:

- Constantinople brings 8 points and each other Byzantine city an army keeps brings 4. The line is 12 and points last 20 turns, as after a Peace. Towns that turn barbarian bring none.
- They are weighed once, at the end of the turn, by where the fall leaves the conqueror, together with anything else it gained that turn. The attack card, the AI and the end of the turn all use one calculation in core (`conquest_charge`), so they can't disagree. The card and the AI count the gains already certain for that turn: an occupied city that burns down. A Peace signed or a city taken that same turn can still change the total.
- The weight needs every known empire's lawful number of cities, so that number is public. Beside the cities an empire holds, it can tell that some city is only occupied, but not which.
- Nobody is left to pay or be paid. A payment Byzantium still owed or was owed ends, and the other side is told.

**What this changes in older decisions.** [Limited wars](29-limited-wars.md) left out "Gold in a settlement". That is reversed for a Peace that hands cities back. It left out a war score as "hidden arithmetic"; there is still none in the rules. [Imposed Peace](29-imposed-peace.md) is unchanged. *(Edited 31 December 2026: a War no longer ends by itself, so what an open offer returned at the War's last turn no longer matters: [weariness never ends a war](31-weariness-never-ends-a-war.md).)*

The table for trades and treaties in [the negotiating table](29-negotiating-table.md) is unchanged.

*(Edited 31 December 2026: Gold can also be paid each turn for 30 turns: [reparations](31-reparations.md).)*

**Considered and left out.** Weighing the loser's position too (Sam: "probably not"). Repricing old conquests as a team grows. Making up missed payments, interest, or a War for not paying. Payments without a city handed back, and between more than two empires: ordinary deals cover the first.

**Not measured.** No balance simulations were run, on Sam's instruction of 30 December: too much is changing at once.
