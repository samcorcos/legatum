# Technologies get cheaper only along trade roads

**Date:** 2026-12-31 (maintainer; [#4756](https://github.com/samcorcos/legatum/issues/4756))

**Decision:** An empire that knows a technology makes it 10% cheaper for you, up to 50%, only while an open trade road joins the two of you. Education's further 5% needs such an empire too. Before this, every living empire that knew it counted, wherever it was.

**Why,** in the maintainer's words: a technology others know should still get cheaper, but

> they should be connected to trade and roads somehow because historically that's really how it worked. … technology spreads when it's connected by a trade network. … It shouldn't just be everyone in the game automatically gets it.

**Chosen while building (he has not ruled on these):**

| What | Choice | Why |
| --- | --- | --- |
| Which roads count | The ones trade deals use. Goods pass through land at Peace with both sides. War between the two, or a hostile army on the only road, closes it | One rule for everything that travels by road |
| Teammates and allies | Nothing without a road | "Connected by a trade network" |
| Empires you have not met | Nothing, even if a road happens to join you | The price would tell you about an empire you don't know |
| When a road opens or closes | Prices change from the next turn | The price you are shown is the price you pay |
| What Research says | It names the empires that make the technology cheaper. For the others it gives only their number | The number was already public. Names would tell you which empire knows what. A technology you already have or skip shows no names and no discount, online too |
| Size of the discount | Unchanged: 10% each, up to 50%, plus Education's 5% | He asked only for who counts |

**What it does to prices.** Counted on 66 saved positions already in the repository, 19 of them from recorded human games. No new games were played, so this doesn't show how empires would play differently.

| Around turn | Positions | Empires | Other empires joined to a typical one | Joined to none | Cost of technologies open to research, against the old rule | Discount on technologies another empire already has: before, now |
| --- | --- | --- | --- | --- | --- | --- |
| 50 (40–65) | 8 | 37 | 0 of 4 | 100% | +4% | 13%, 0% |
| 100 (74–120) | 14 | 73 | 1 of 4 or 5 | 41% | see below | 21%, 6% |
| 150 (130–170) | 34 | 192 | 2 of 5 | 28% | +6% | 22%, 7% |
| 200 (180–245) | 10 | 56 | 1 of 5 | 34% | +5% | 23%, 6% |

- Overall cost rises little because most technologies an empire can research next are ones nobody else has. The empire that is behind loses most: a technology others already have costs it about 15% to 22% more than before.
- Around turn 100 the saved positions show no change, but most were saved under an older technology tree and offer only one technology each. The last column doesn't depend on that.
- Only roads join two empires. Goods don't cross water, so an empire alone on an island gets no discount. The first roads need Engineering, or the Mongols' Yam Relay Station. The earliest seen was on turn 74.
- War and armies on the road matter more than missing roads. With no War and no armies on the map, all but 4% to 6% of empires would be joined to somebody by turns 150 and 200.

**Help for empires that are behind gets smaller.** The same day the maintainer named cheaper technology as the fair way to help them: it "raises the floor" and doesn't slow the leader ([decision](31-help-those-behind-never-penalize-the-leader.md)). This change keeps that help but makes it smaller. The discount on technologies another empire already has falls from about 22% to 7% near turn 150, and from 13% to nothing near turn 50, before roads exist.

**Open for the maintainer:** 20% for each joined empire instead of 10%, with the same 50% limit. That would give back part of the help and still need a road. **Decided 2027-01-01: yes, 20%** ([decision](../2027-01/01-technology-by-road-twenty-percent.md)).

**Not changed:** the discount's size, and how AI empires build roads or make Peace. They choose research by the new prices but don't yet value a road or a Peace for the technologies it would bring. The positions they imagined while looking ahead didn't have the real prices either. [#4797](https://github.com/samcorcos/legatum/issues/4797) fixed most of them the same day ([note](../../../status/ai-landings/2026-12/31-search-knows-who-makes-technologies-cheaper.md)).
