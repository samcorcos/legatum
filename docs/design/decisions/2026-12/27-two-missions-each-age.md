# Two missions for every Age, 1 VP each, and the city does the work

Sam, 2026-12-27, after a 100-turn game as Germany with mission trees on · [Issue #3520](https://github.com/samcorcos/legatum/issues/3520) · replaces the tree shape and VP in `27-mission-trees.md` and the forks and joins in `27-mission-tree-goals-and-prizes.md`

**What was wrong.** He had 0 VP at turn 100. The tree offered 21 VP, and one late mission paid 3, in a game played to 10: "total overkill". He had to remember each step of a mission he had already chosen: "otherwise it becomes tedious".

**Decided by Sam.**

1. Missions come by Age from the Classical on, two for each, and every mission is worth 1 VP: 16 in all.
2. Finishing either one opens the next Age's pair.
3. VP come only from missions and captured original capitals. World wonders become a mission, tied to the people where one fits and any wonder where none does. Nobody competes for them. This reverses "let's keep wonders and captured capitals worth VP for now" from earlier the same day.
4. Picking a city for a mission assigns the city to it. There is no separate switch. It can be cancelled.
5. Later the same day, as a trial for the next playtest: "keep one big last mission at the bottom. we'll try it" (relayed by the agent he told). The Future Age keeps its pair. Its second mission (chapter 8, route 2) is drawn alone and largest as the tree's finish and has the tree's best prize. It is still worth 1 VP and opens like its partner. Sam agreed to this shape ("yes that sounds right to me", relayed by the same agent).

He also floated one to three missions an Age, and 2 VP for Future ones. Not built: equal numbers are easier to read.

**Proposed by Claude, accepted by Sam.** From the Industrial Age on, a mission scores only while its city is held, so rivals always have somewhere to march.

**Design (agents' calls, open to change after playtests).**

- All 13 peoples change at once, where the plan had been Switzerland first. Sam asked to "implement everything now", and trees of different shapes and VP can't share a game fairly.
- At most two missions under way, one in each city.
- One of each pair can always be begun, whatever the map and the rivals, because a pair nobody can finish would end the tree there. A test checks it.
- The city builds, trains and runs the project. It never spends Gold, sends gifts or moves units.
- The player picks the world wonder and its tile. It is one choice in a whole game and it clears the tile, and city automation already leaves wonders to the player.
- Troops count when the mission's city trains or buys them, wherever they go next. Before, they had to wait beside the city, and a city whose units marched off trained more without end.
- Prizes and Gold from deals don't count toward saving Gold: some prizes paid for the whole of the partner mission.
- An empire has one world wonder at a time. If it is razed with its city, another may be raised; if it is captured, it must be retaken. (The limit was removed on 2026-12-31: [no limit on world wonders](31-no-world-wonder-limit.md).)
- A build the player picks by hand comes first, then the city goes back to its mission.
- Gold saved, troops trained and growth stay done once reached, so nobody has to sit on a treasury while the rest is built.
- AI empires plan their own builds as before.
- The goal names, reasons and prizes tried on Switzerland now go to every people.

**Changed after simulations, 2026-12-27 (an agent's call, open to the maintainer's playtest).** Numbers: `docs/sim-results/2026-12-27-two-missions-each-age.md`.

- **Missions ask for about 30% less** Gold, work, waiting and growth. Games ran 21 turns longer than on the old trees, and 30% of them passed turn 300. This takes both back to the old level. Three missions at once did less and gave up a choice, and changing how the AI picks missions did nothing.
- **Rome's Colonia moves to the Machine Age** ("Settle among enemies") and a level 2 veteran is enough. Level 3 stays in games without missions. In the Classical Age 4 of 300 AI Romes finished it. The Classical mission is now "Give land to the poor": two growths and two melee units. AI Rome still rarely founds the Colonia (founded in 8 of 300 games, the mission finished in 7), because it raises few veterans.
  The Colonia then moved to the Medieval Age, and 1-2 changed again: see `28-mission-fixes-after-second-review.md`.
- **A mission never finishes on the turn it begins**, so a rival always sees it under way.

**What would change our mind.** Games much longer than the old tree's median of 253 turns, or a leader decided earlier than before. Then change how many missions there are, not what each is worth.
