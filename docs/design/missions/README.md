# Mission trees

Issue [#3430](https://github.com/samcorcos/legatum/issues/3430). How every game is scored, since 2026-12-28 (`docs/design/decisions/2026-12/28-missions-are-the-standard-game.md`). Why it exists: `docs/design/decisions/2026-12/27-investment-and-victory.md`.

Missions are the way to earn VP. Captured capitals are the only other way: a world wonder is the work of a mission and scores nothing by itself. The target (10 VP for each player) and the ten-turn hold do not change. Why it has this shape: `docs/design/decisions/2026-12/27-two-missions-each-age.md`.

## How it plays

- Every people has one tree: **two missions for each Age from the Classical to the Future, 16 in all, worth 1 VP each.**
- A pair opens when its World Age begins, to an empire that has done **either** mission of the Age before. One Age later it opens to everyone, except the last pair. The one you skipped stays open.
- **At least 7 of the 16 need a fight with a rival empire**, so an empire that never fights stops at 9 VP of the 10 it needs (`docs/design/decisions/2026-12/30-missions-need-a-fight.md`). Byzantium is the exception: its three `Take` missions can also be satisfied by Buy a city, leaving 4 combat-only missions while #4191's battle requirement still prevents a peaceful win (`docs/design/decisions/2027-01/02-byzantium-buys-count-for-take.md`).
- A mission to take a city **names real ones on this map**, two more than it needs, and any of them counts. For Seize the craftsmen you choose one of the known Forge cities when you begin. Only that city counts. Before you begin, the card shows the cities it would name now, and they follow the game. Once you begin they never change. It names only cities your army has a known way to. If too few are left, the mission is cancelled (`legatum-rules/references/missions.md`, "Named cities").
- **Six missions ask for a payment** (`docs/design/decisions/2026-12/31-missions-that-ask-for-a-payment.md`): take a city from one named rival, then give it back in a Peace that pays you Gold at once, Gold each turn, or a resource you lack each turn ([Gold each turn](../decisions/2026-12/31-reparations.md)).
- You begin a mission **by picking its city**. What the city already has (a building, a road, Walls) counts as done. Everything else counts from that turn. At most two missions at a time, one in each city.
- **The city then works on it by itself**: it builds what the mission asks for, trains the new units, then runs the project. Gold, gifts, treaties, marching and fighting stay with the player. A project the player picks there runs until they change it, and the mission waits. A province's governor waits for the mission. Cancelling stops it.
- Missions from the Industrial Age on score while you hold their city, so a rival can march on them. Earlier ones score for good.
- A mission scores at the end of a turn when all its deeds are done, never on the turn it begins.
- You may move a mission to another city, which starts it over. Losing its city before it is done ends it.
- One mission in each tree builds a world wonder. There is no race: other empires never close it.
- Finishing a mission the first time gives a **prize**: units only for a mission that needs a fight (or Byzantium's buyable `Take` missions), otherwise a building or Gold (Food for the Inca).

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
   **Waiting is not a mission.** At most four `Work` deeds in a tree, never two in one mission, never more than 8 turns; at most four `Garrison` (10 turns, 4 units) and two `Peace` (14 turns). Prefer deeds the player does on the map: `Take`, `Rout`, `Ring`, `Encamp`, `Concession`, `Raid`, `Voyage`, `Tour`, `Road`, `Link`, `Found`, `Improve`, `Abroad`. **No two missions anywhere ask for the same set of deeds**, not even in two trees: somebody should be able to name the people from the deeds alone. The kind counts, not the number (`no_two_peoples_share_a_set_of_deeds`).
5. **Two different roads in each pair.** One needs a fight with a rival, the other does not: it builds, trades, travels, pillages or trains. At most one Age in a tree may have two that need a fight (a test checks it). In 200 games, an empire finished one of the pair in 38% of the Ages where both needed a fight and 68% where one did. A peaceful mission should prepare the next War or ambition: the road the army will use, the ally, the Gold.
6. **Seven that fight.** At least 7 missions have a `Take`, a `Rout`, a `Raze` or a `Concession`, so nobody reaches 10 VP in peace (Byzantium has 4 combat-only missions plus 3 buyable `Take` missions; `docs/design/decisions/2027-01/02-byzantium-buys-count-for-take.md`). Barbarians, pillage, garrisons and training don't count. A test checks it.
   **Counts.** `Rout` names a class of unit or a place, never both, and asks for two or three. `Hold` is three turns.
   **Terms.** An army only occupies a city until a Peace. `Taken`, `Hold`, `Return` and `Triumph` never ask for the land. Neither does `Concession`, which asks for one city back and a payment in the same Peace. The 208 missions hold 11 `Taken`, 13 `Hold`, 6 `Return`, 2 `Triumph`, 5 `Keep` and 6 `Concession`. Keep them mixed: at least 8 `Taken`, and at most one `Concession` in a tree. Choose the terms by how the real War ended. At most two `Keep` in a tree, never in neighbouring chapters: each city kept brings the neighbours closer to uniting. The Celts sack what they take, so only `Taken` fits them. `Tribute` can't go with a city still occupied.
   **A payment (`Concession`).** `Resource` asks for what the player lacks, and for 5 Gold a turn when nobody can supply it. `Gold` asks the nearest rival for 100 Gold, or 5 a turn. `Tribute` asks the nearest for 5 a turn, `Richest` the one with the most Gold. Write `why` and the history so that they fit whatever is asked and whoever is named. The Celts sack the cities they take and the Inca have no Gold, so neither gets one. It is never in chapter 1 or 7.
   **Never stuck.** One Age later a pair opens to everyone, so a hard mission closes nothing. Only the last pair always needs one of chapter 7, so **one of chapter 7 must be open to any empire on any land**: sites only `Provincial` or `Capital`, deeds only `Grow`, `Build`, `Fortify`, `Road`, `Garrison`, `Treasury`, `Work`, `Link` up to 3, farms, `Voyage`, `Tour` up to 3 or `Wonder`. At least ten missions of each tree must be possible on flat land with no coast and no river. The two of a pair never share an empire-wide deed (`Treasury`, `Gift`, `Subsidy`, `Tribute`, `Friends`, `Abroad`, `Peace`, `Raid`, `Found`). Two `Take` or two `Rout` may share a pair: one city or one unit never pays for both.
   "Capital" here means the empire's home: its capital, else its own first capital if it holds it, else its largest city (`missions::home`).
   **The finish.** The last mission of the tree (chapter 8, route 2) is drawn largest. Make it a goal worth ending on, an answer to the tree's opening question, with the tree's most valuable prize: two or three units of the Future Age worth 1,400 to 1,700 Production if it needs a fight, otherwise 3,000 Gold, or 1,500 Food for the Inca. A test checks it.
   **New troops (`Muster`) only in the Classical Age, or one unit later.** Units stop counting when the empire enters a new era, so a later mission can be impossible for many turns (`docs/learnings/2026-12/30-new-troops-stall-missions.md`).
7. **Fit the people.** Lean on what it does well and what it lacks (`legatum-factions` skill, `legatum-rules/references/factions.md`). `GreatDeed` is the people's own great deed (`data.ts::GREAT_DEED`): use it once. Rome's Colonia belongs in the first two chapters, like `Found`: later there is little free land beside a rival. Russia, the Aztecs and the Celts have none.
   Mongols have no Walls, the Inca have no Gold, Egypt has no Production yield (under Industry, now default, Egypt can still build Workshop, Forge, Factory, and Highland Park with 0 Production yield for their strategic industrial utility; see `crates/core/src/industry.rs`), Rome trains no Settlers, the Aztecs have no horses, the Celts sack the cities they take (never `Conquered`).
8. **One wonder.** Exactly one mission has `Wonder(Some(building))`, never in the Classical Age. Pick the world wonder that belongs to this people or its story if there is one; otherwise `Wonder(None)`, any wonder the city can build, told through a great work of this people's own. The nine and their Ages: Marib Dam 1, Great Library 2 (needs a Library), Grand Canal 3, Venetian Arsenal 4, Suez Canal 5 (needs 2 Banks), Highland Park Ford Plant 6 (needs a Factory), Bletchley Park 7, Kennedy Space Center 8, Fab 18 9. A wonder is a lot of Production, so give it one light deed beside it at most.
9. **Effort.** Each Age lasts about 25 to 30 turns, and a player may have two missions going. Aim at 15 to 25 turns of attention each. The **prize** should be something a later mission uses, never what its own mission asks for (no Gold prize for a mission that asks for `Gift` or `Treasury`; a test checks it. One gap is allowed: a building prize pays its cost in Gold when the city already has that building, so India's 2-1 asks for 100 Gold and could pay 200): about 150 to 300 Production up to the Renaissance, up to about 600 after, counting 2 Gold as 1 Production; only the finish gives more. A mission open to every empire has a cost ceiling for its Age (`a_mission_everyone_may_need_has_a_fair_cost`). Units are only for missions that need a fight. The Inca get Food where others get Gold. A building prize is at most two Ages old.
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
