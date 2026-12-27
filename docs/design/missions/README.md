# Mission trees

Issue [#3430](https://github.com/samcorcos/legatum/issues/3430). Opt-in beta for Standard games. Why it exists: `docs/design/decisions/2026-12/27-investment-and-victory.md`.

Missions replace Age cards and the standalone faction goal as the way to earn VP. World wonders and captured capitals still score. The target (10 VP for each player) and the ten-turn hold do not change.

## How it plays

- Every people has one tree: three branches, four chapters, 12 missions. A mission is worth 1, 1, 2 or 3 VP by chapter, 21 in all, so nobody has to finish the tree.
- A chapter opens for everyone when its World Age begins (Classical, Renaissance, Machine Age, World War). A mission also needs the one above it in its branch.
- You begin a mission **in a city you choose**. What the city already has (a building, a road, Walls) counts as done. Everything else counts from that turn, and every mission has at least one deed that only new effort can finish. One mission at a time in each branch, and one at a time in each city.
- Missions of chapters 1 and 2 score for good. Missions of chapters 3 and 4 score while you hold their city, so a rival can march on them.
- You may move a mission to another city, which starts it over. Losing its city before it is done ends it, and you may begin it again elsewhere.

## Goals and prizes (Switzerland so far)

Why: `docs/design/decisions/2026-12/27-mission-tree-goals-and-prizes.md`. A tree may give every mission a `Goal` in `Tree::goals`. Then:

- The **name** is something to do, as an order: "Tunnel the Alps". The history moves below it.
- **Why** is one sentence to the player, 90 characters at most, that never mentions VP.
- **Needs** name the missions that open it, all from the chapter before. Fork at least once and join at least twice. Exactly one mission is the finish; it alone may need missions of its own chapter, and it takes the middle branch's last place.
- The **prize** should be something a later mission uses, never the very building its own mission asks for. Price it near its chapter's effort: about 150 to 300 Production in chapters 1 and 2, up to about 600 in chapters 3 and 4, counting 2 Gold as 1 Production.

## Where things live

| What | Where |
| --- | --- |
| The trees (names, history, sites, deeds) | `crates/core/src/missions/trees/<people>.rs` |
| The words a tree can use | `crates/core/src/missions/grammar.rs` |
| Sources for every history card | `docs/design/missions/<people>.md` |
| Paintings | `app/src/assets/missions/<people>-<branch 1-3>-<chapter 1-4>.webp` |

The engine writes the rule text from the data. Never repeat the rule in the history.

## Writing a tree

1. **Start from a real episode.** Name the place, the people and what they did. Use at least one solid source for each mission (a museum, UNESCO, a university press, an encyclopedia with named authors, a primary text). Put the link and the exact claim it supports in the people's source file. Open the page and check it. Where historians disagree or a story is legend, say so in the card or pick another episode.
2. **Tell it straight.** Conquest, slavery and forced labour are named when they were part of the story. No glorifying, no lecturing. No loaded modern symbols, and nothing from the Nazi period for Germany except as something its victims or opponents did.
3. **Make it inconvenient.** Think of EU4: the mission asks for the place you would not have picked, at a time that costs you something. Ask what the player gives up. A site far from home, a small town, a frontier under threat, turns spent on a project instead of a building, an army standing still, peace when a neighbour is weak. A lone `Build` or a small `Grow` in any city is routine play and fails review. Never just take something away from the player.
   **Waiting is not a mission.** `Work` stops the city's builds and nothing else happens, so a tree has at most three `Work` deeds, never two in one mission, never more than 12 turns. `Garrison` and `Peace` runs are waiting too: at most four `Garrison` in a tree, at most 15 turns, and `Peace` at most 20. Prefer deeds the player does on the map: `Road`, `Link`, `Found`, `Improve`, `Muster`, `Repel`, `Raid`, `Camps`, `Gift`, `Abroad`, `Conquer`, `Friends`, or a town grown somewhere awkward. No two missions in a tree ask for the same set of deeds. A test checks these limits.
4. **Make the deed fit the story, and the people.** Lean on what this people does well and what it lacks (`legatum-factions` skill, `legatum-rules/references/factions.md`). `GreatDeed` is the people's old faction goal; use it once, in chapter 3 or 4 where possible. Russia and the Aztecs do not use it (Scorched Earth and the New Fire destroy what the player built).
5. **Three different branches.** Usually one that builds inward, one that reaches outward, one that fights or defends. At least one whole branch must be possible without ever going to War, and at least one without a border site or map luck. Within a branch, one mission should set up the next: a frontier fort becomes a market town, which becomes an arsenal.
6. **No dead ends.** A mission that can't begin closes the rest of its branch. Every mission has a deed that starts from nothing when it begins (`Grow`, `Work`, `Muster`, `Garrison`, `Found`, `Conquer`, `Repel`, `Raid`, `Gift`, `Abroad`, `Treasury`, `Peace`, `Camps`); `Build`, `Improve`, `Road`, `Link`, `Fortify`, `Veterans`, `Friends` and `GreatDeed` may already be true. The capital is not asked to build or improve anything, because it will already have it. `Small` is at least 3, 6, 8 and 10 by chapter: towns grow. `Distant` is at most 6 in chapters 1 and 2, and 7 after that. `Friends` is at most 2, `Found` only in chapter 1 (later the map is full), at most two `Highland` missions in a branch, and at most two `Peace` deeds in a tree. No mission is waiting alone. Every tree has at least one `Conquer` or `Raid`. One whole branch does without `Friends`, `Abroad`, `Gift` and `Peace`, because rivals can refuse those for free. Two missions of the same chapter never share an empire-wide deed (`Treasury`, `Gift`, `Friends`, `Abroad`, `Peace`, `Conquer`, `Raid`, `Camps`, `Found`): one hoard would pay for both.
7. **Nothing impossible.** Everything a mission needs must be known by its chapter's Age. Mongols have no Walls, the Inca have no Gold, Egypt has no Workshop line, Rome trains no Settlers, the Aztecs have no horses, the Celts sack the cities they take. `Conquered` and `Conquer` for the Celts: use `Conquer` only (a sack counts).
8. **Effort.** A chapter 1 mission should take about 15 to 25 turns of real attention, chapter 4 about 30 to 40. One to three deeds each. A chapter 4 mission always has a deed that takes many turns (growth, a project, a garrison, Peace, or three raids or kills), so nobody can buy units, sack a city or be sent a hoard and score 3 VP the same turn. `Improve` asks for at most what a poor site can hold: two mines, or four farms, in a far city.
9. **Words.** Plain language, British spelling, sentence case. Name 24 characters at most, branch name 22, history 45 words at most in one to three sentences. No dashes as punctuation, no "not just X but Y". Curly apostrophes.

## Which Age allows what

A mission may ask for anything unlocked by its chapter's Age (chapter 1: Age 2, chapter 2: Age 4, chapter 3: Age 6, chapter 4: Age 7). A test checks it.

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

Roads come from Roadworks (reach 6 tiles, 10 with Railways; the Inca Tambos reach farther), so `Road` before a chapter 2 mission is hard. Walls upgrades: one is possible from Age 2, more from Age 4. World wonders score on their own, so no mission asks for one.
