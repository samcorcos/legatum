# Easier AI levels weaken barbarians too

2026-12-31, Sam ([#4481](https://github.com/samcorcos/legatum/issues/4481)).

**Decided by Sam.** Easy and Very Easy must weaken barbarians in some way. He thought the existing combat cut might be enough, and asked to make sure it applied. It didn't: [#4324](https://github.com/samcorcos/legatum/pull/4324) gave barbarians none.

**How it is built (agent's choices).**

- Barbarian units lose the same share of base strength as AI empires' units: 20% on Very Easy, 5% on Easy.
- When AI empires have different levels, barbarians follow the hardest one. The level doesn't change when an empire is eliminated. A game with no AI empire has full-strength barbarians.
- They behave the same on every level. They only count their own weaker strength when they judge a fight.
