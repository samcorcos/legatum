# 2026-12-30: Easy and Normal are the Hard AI with handicaps

Pull request [#4324](https://github.com/samcorcos/legatum/pull/4324).

**What the maintainer asked for:** "I want all of the AIs to be hard, just the same base engine as hard. But just with a bunch of nerfs." He suggested weaker units and slower Production and Science, with pointers from Civ 6, which gives the AI bonuses on high difficulties: "We basically just do the opposite of that. Make hard really good, and then nerf for normal and for easy." The exact numbers were left to us.

**Decided**

1. **One AI.** Easy, Normal and Hard empires all play the Hard AI, with its planning and battle search.
2. **Two handicaps.** An Easy or Normal AI empire makes less Production, Gold and Science in every city, and its units have less base combat strength. `crates/core/src/handicap.rs` holds the numbers.
3. **Hard has no handicap, and no level has a bonus.** This is principle 2 of the [Principles of AI Empires](../../principles-of-ai-empires.md), which already allows nerfs for easier levels.
4. **The player can see it.** Each cut is a line in the city and combat breakdowns and counts in every forecast (pillar 5). The lobby says what each level does.
5. **Food is not cut,** so easier empires still grow and settle the map. Cities are not weaker to attack either: their armies already are.

**Why:** Easy and Normal ran on older, weaker decision code that needed its own fixes. For example, neither ever paid for its own missions until #4022, so their games ran to turn 500. Every improvement to Hard now reaches every level.

**Numbers:** see "Measured" below.
