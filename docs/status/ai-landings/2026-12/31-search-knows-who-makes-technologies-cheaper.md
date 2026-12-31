**The positions the AI imagines now have the real technology prices (`search/determinize.rs::determinize_with`, #4797, 2026-12-31, no new parameters). No AI level in the game changes, and no gain in strength was measured.**

When the AI looks ahead by playing imagined positions forward, it has to fill in what it can't see. It gave every rival exactly its own technologies, so no rival ever knew one it still had to research, and the discount for an empire joined by an open trade road was always missing. Now each empire the AI's view names as making a technology cheaper (`TechOption::cheaper_from`) knows that technology there. Nothing else is assumed: `known_by` is a count without names, so it is not used.

**Who uses this.** Only the search settings that play whole imagined positions forward: `k` of 1 or more, or stance search (`s`). The live game (`SearchConfig::live_normal`) and the simulator's default (`fast_normal`) use `k=0`, so they never build one. The battle search builds its own small positions and is unchanged.

**Prices, on 69 saved positions, two imagined positions for each living empire:**

| | Before | Now |
| --- | --- | --- |
| Discounted technologies open to research with the real price | 0 of 274 | 235 of 274 |
| Technologies with a discount the view doesn't show | 0 of 2,872 | 0 of 2,872 |

In the other 39 the empire does know the technology, but no open road joins it to the AI in the imagined position. The price there is 13% to 33% too high (12 to 88 Science), never too low, and never worse than before this change. We replaced the imagined facts with the true ones, one kind at a time, until the price was right:

| What closes the road | Prices | Saved positions |
| --- | --- | --- |
| The rival's joined city is one the AI hasn't seen, and the imagined one stands elsewhere, off the road | 17 | `swiss-hold-biel` (6), `swiss-walls-athens` (6), `celts-break-the-reserve` (2), `war-swiss-hold-biel` (2), `war-golden-horde-thin` (1) |
| Part of the road is land the AI hasn't seen, so the imagined map has no road there | 11 | `mongols-wide-india` (4), `athens-after-the-riflemen` (2), `celts-stop-the-horde` (2), `india-concentrate-early-tanks` (1), `india-finish-early-tanks` (1), `war-golden-horde-thin` (1) |
| An army placed there stands on the road | 8 | `war-swiss-tepid-t180` (4), `athens-take-german-city` (2), `war-swiss-tepid-t220` (2) |
| A road tile belongs to a different empire than in the real game, one at War with either side | 3 | `athens-break-the-hold` (1), `india-concentrate-early-tanks` (1), `india-finish-early-tanks` (1) |

We accept all four as limits. The view says that a road is open, never which one, so a repair would have to guess the route, the rival's city or where armies are not.

**What else a rival's extra technologies change there.** All of it follows from something the AI knows to be true:

- The rival can build the units and buildings, and gets the yields, that those technologies allow. Its army and cities at the start are the same.
- Its public progress (era and number of technologies), which the win estimate reads, gets closer to the real figure: the average error falls from 294 to 262 points, where an era is worth 1,000. Too low an era happens less often (386 instead of 500 of 3,740 rivals), too high slightly more often (508 instead of 500). It can be too high because rivals still also get everything the AI knows, as before.
- Barbarians use a technology once half the living empires know it. In 26 cases an imagined position now passes that mark for a technology the AI lacks.

**Prerequisites.** The view names every technology a joined empire has and the AI lacks, prerequisites included. The first version also filled in prerequisites that weren't named. It gave 25 wrong discounts, in old saved positions whose empires lack a prerequisite, so a prerequisite the AI lacks is only given when it is named. A teammate, which otherwise starts with no technologies there, also gets the prerequisites the AI knows.

**Turn time,** 22 empires on 4 saved positions (turns 140 to 243), best of 9 runs each, on one 4-core machine: the live setting took 131 ms in total before and 130 ms after. The experimental setting that plays positions forward (`in_app`) took 3,130 ms and 3,217 ms. 20 of the 22 were unchanged. The other two, both on the turn-168 position, took 8% and 32% longer (210 to 227 ms and 214 to 283 ms), because the imagined games went differently. All 22 empires gave the same orders in both settings.

**Checks.** `human_bench.py` against master `ede815ce18`: `Gate: PASS`, every recorded-game figure identical, as expected when the code isn't reached. No recorded game changed. Balance and paired strength simulations are paused, so none were run.
