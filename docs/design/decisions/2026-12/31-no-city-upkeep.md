# No Gold cost for owning more cities

**Date:** 2026-12-31 (maintainer; [#4587](https://github.com/samcorcos/legatum/issues/4587))

**Decision:** City upkeep is removed. Owning more cities costs no Gold, for any empire. This replaces the rule of 2026-11-26 and the line "City upkeep stays" in [the principles follow-up](30-principles-follow-up.md), which an agent chose.

**Why,** in the maintainer's words:

> the more I think about the "it costs more gold to maintain cities after a certain point", the more it feels like an arbitrary penalty for winning, which is a thing I've stated in the prinicples doc that I want to avoid. rubber bands feel bad when they're arbitrary (ie your'e winning so this bad thing happens to you so that you aren't winning so hard)
>
> leaning more into the diplomacy system and other balancing mechanisms is a stronger idea. can we remove the arbitrary gold cost as civs increase city count?

**What follows from it:**

- The Principles of Economy no longer say that a larger empire may cost more to govern. An agent added that sentence on 2026-12-29 (#4176).
- Code of Laws loses "1 more city is free of upkeep". It still claims a second-ring tile for every city.
- India's Revenue Office loses its waiver, because there is no charge left to waive. For now it has the Market's numbers, and the Imperial Diwan still needs one in every city. Giving it an effect of its own is a separate question.

**Known cost:** the rule was added to slow runaway conquerors, and it did ([measurements](../../../learnings/2026-11/26-city-upkeep-catch-up.md)). Expect a large empire to be harder to stop until rivals unite against it reliably (#3937, #4278). No balance simulation was run for this change.
