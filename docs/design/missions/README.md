# Mission trees

Issue [#3430](https://github.com/samcorcos/legatum/issues/3430). How every game is scored, since 2026-12-28 (`docs/design/decisions/2026-12/28-missions-are-the-standard-game.md`). Why it exists: `docs/design/decisions/2026-12/27-investment-and-victory.md`.

Missions are the way to earn VP. Captured capitals are the only other way: a world wonder is the work of a mission and scores nothing by itself. The target (10 VP for each player) and the ten-turn hold do not change. Why it has this shape: `docs/design/decisions/2026-12/27-two-missions-each-age.md`.

## How it plays

- Every people has one tree: **two missions for each Age from the Classical to the Future, 16 in all, worth 1 VP each.**
- A pair opens when its World Age begins, to an empire that has done **either** mission of the Age before. The one you skipped stays open.
- You begin a mission **by picking its city**. What the city already has (a building, a road, Walls) counts as done. Everything else counts from that turn. At most two missions at a time, one in each city.
- **The city then works on it by itself**: it builds what the mission asks for, trains the new units, then runs the project. Gold, gifts, treaties, marching and fighting stay with the player. A project the player picks there runs until they change it, and the mission waits. Automate waits for the mission. Cancelling stops it.
- Missions from the Industrial Age on score while you hold their city, so a rival can march on them. Earlier ones score for good.
- A mission scores at the end of a turn when all its deeds are done, never on the turn it begins.
- You may move a mission to another city, which starts it over. Losing its city before it is done ends it.
- One mission in each tree builds a world wonder. There is no race: other empires never close it.
- Finishing a mission the first time gives a **prize**: Gold, units or a building.

## Where things live

| What | Where |
| --- | --- |
| The trees (names, history, sites, deeds) | `crates/core/src/missions/trees/<people>.rs` |
| The words a tree can use | `crates/core/src/missions/grammar.rs` |
| Sources for every history card | `docs/design/missions/<people>.md` |
| Paintings | `app/src/assets/missions/<people>-<chapter 1-8>-<route 1-2>.webp` (chapter 1 is the Classical Age, 8 the Future; route 1 is the left mission) |

The engine writes the rule text from the data. Never repeat the rule in the history.

**Changing a deed or a slot.** A saved game keeps its progress by the mission's slot and the deed's place in its list. Any change to a tree's deeds, their numbers or order, or to which slot a mission has, means raising `EDITION` in `crates/core/src/missions/mod.rs`. Games saved with other trees are then refused with a plain message. The test `the_edition_changes_with_the_deeds` fails until you do and prints the line to add. Names, history, sites and prizes don't need it.

## Writing a tree

1. **Start from a real episode.** Name the place, the people and what they did. Use at least one solid source for each mission (a museum, UNESCO, a university press, an encyclopedia with named authors, a primary text). Put the link and the exact claim it supports in the people's source file. Open the page and check it. Where historians disagree or a story is legend, say so in the card or pick another episode.
2. **Tell it straight.** Conquest, slavery and forced labour are named when they were part of the story. No glorifying, no lecturing. No loaded modern symbols, and nothing from the Nazi period for Germany except as something its victims or opponents did.
3. **A goal, not a caption.** The name is something to do, as an order: "Tunnel the Alps". `why` is one sentence to the player, 90 characters at most, that never mentions VP. Prefer episodes from around the mission's Age; where this people's history does not reach that far, use its descendants, its country or its heirs, and say so plainly.
4. **Make it inconvenient.** Think of EU4: the mission asks for the place you would not have picked, at a time that costs you something. A lone `Build` or a small `Grow` in any city is routine play and fails review. Never take something away from the player.
   **Waiting is not a mission.** At most four `Work` deeds in a tree, never two in one mission, never more than 8 turns; at most four `Garrison` (10 turns, 4 units) and two `Peace` (14 turns). Prefer deeds the player does on the map: `Road`, `Link`, `Found`, `Improve`, `Muster`, `Repel`, `Raid`, `Camps`, `Gift`, `Abroad`, `Conquer`, `Friends`, or a town grown somewhere awkward. No two missions in a tree ask for the same set of deeds.
5. **Two different roads in each pair.** One builds or reaches out, the other fights, trades or takes a risk, so a player chooses by the game they are in. At least one should have a deed the player must do (`Found`, `Conquer`, `Raid`, `Repel`, `Camps`, `Gift`, `Friends`, `Abroad`, `Wonder`, `Veterans` or `GreatDeed`): the city does the rest by itself.
   These pairs still have none. Look at them again after the maintainer's next playtest: Athens 1, Germany 1, Egypt 4, Inca 2, 5 and 8, Russia 5, Aztecs 8 and Switzerland 8.
6. **Never stuck.** Either mission of a pair opens the next Age, so **at least one of each pair must be open to any empire on any map**: its sites are only `Provincial`, `Capital`, `Small`, or `Distant` up to 5 (4 in the Classical Age), and its deeds only `Grow`, `Build`, `Fortify`, `Road`, `Garrison`, `Treasury`, `Work` or `Link` up to 2. A `Muster` needs current-era or newer units, so keep it on the other route where a missing material cannot close the next chapter. Every mission has a deed that starts from nothing when it begins. The two of a pair never share an empire-wide deed (`Treasury`, `Gift`, `Friends`, `Abroad`, `Peace`, `Conquer`, `Raid`, `Camps`, `Found`).
   "Capital" here means the empire's home: its capital, else its own first capital if it holds it, else its largest city (`missions::home`). So losing the capital closes no pair. A test runs every people with the capital lost and retaken.
   **The finish.** The last mission of the tree (chapter 8, route 2) is drawn largest. Make it a goal worth ending on, an answer to the tree's opening question, with the tree's most valuable prize: two or three units of the Future Age, worth 1,400 to 1,700 Production. A test checks it.
7. **Fit the people.** Lean on what it does well and what it lacks (`legatum-factions` skill, `legatum-rules/references/factions.md`). `GreatDeed` is the people's own great deed (`data.ts::GREAT_DEED`): use it once. Rome's Colonia belongs in the first two chapters, like `Found`: later there is little free land beside a rival. Russia and the Aztecs have none. At least two missions `Conquer` or `Raid`.
   Mongols have no Walls, the Inca have no Gold, Egypt has no Production yield (under Industry, now default, Egypt can still build Workshop, Forge, Factory, and Highland Park with 0 Production yield for their strategic industrial utility; see `crates/core/src/industry.rs`), Rome trains no Settlers, the Aztecs have no horses, the Celts sack the cities they take (use `Conquer`, never `Conquered`).
8. **One wonder.** Exactly one mission has `Wonder(Some(building))`, never in the Classical Age. Pick the world wonder that belongs to this people or its story if there is one; otherwise `Wonder(None)`, any wonder the city can build, told through a great work of this people's own. The nine and their Ages: Marib Dam 1, Great Library 2 (needs a Library), Grand Canal 3, Venetian Arsenal 4, Suez Canal 5 (needs 2 Banks), Highland Park Ford Plant 6 (needs a Factory), Bletchley Park 7, Kennedy Space Center 8, Fab 18 9. A wonder is a lot of Production, so give it one light deed beside it at most.
9. **Effort.** Each Age lasts about 25 to 30 turns, and a player may have two missions going. Aim at 15 to 25 turns of attention each. The **prize** should be something a later mission uses, never what its own mission asks for (no Gold prize for a mission that asks for `Gift` or `Treasury`; a test checks it. One gap is allowed: a building prize pays its cost in Gold when the city already has that building, so India's 2-1 asks for 100 Gold and could pay 200): about 150 to 300 Production up to the Renaissance, up to about 600 after, counting 2 Gold as 1 Production; only the finish gives more. A mission open to every empire has a cost ceiling for its Age (`a_mission_everyone_may_need_has_a_fair_cost`). Give the Inca units only; what would be Gold reaches them as Food.
   By chapter, `Small` is at least 3, 4, 6, 7, 8, 9, 10, 10. `Distant` is at most 4 in the Classical Age, 6 up to the Renaissance and 7 after. `Found` only in the first two chapters. `Road`, `Link` and Walls upgrades not in the first.
10. **Words.** Plain language, British spelling, sentence case. Name 24 characters at most, history 45 words at most in one to three sentences. No dashes as punctuation, no "not just X but Y". Curly apostrophes.

## Which Age allows what

A mission may ask for anything unlocked by its own Age (chapter 1 is Age 2, chapter 8 is Age 9). A test checks it: `cargo test -p legatum-core --lib missions::tests::tree_<people>`.

| Age | Buildings |
| --- | --- |
| 1 | Granary, Workshop, Market, Library, Walls, Imperial Diwan |
| 2 | Forge, Roadworks, Walls of Constantinople |
| 3 | Mill, University, Agoge |
| 4 | Bank |
| 5 | Factory |
| 6 | Stock Exchange |
| 7 | Research Lab |
| 8 | Supermarket, Air Defence |

Roads come from Roadworks (reach 8 tiles, 12 with Railways; the Inca Tambos 10 and 14), so `Road` before a chapter 2 mission is hard. Walls upgrades: one is possible from Age 2, more from Age 4.
