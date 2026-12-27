# Mission trees (Beta)

Part of the Legatum rules reference (index: `index.md`). Answers: What replaces Age cards and faction goals in a missions game, how does a mission begin, count, score and get lost, and where do the trees live?

Code: `core::missions` (`mod.rs` engine, `grammar.rs` words, `trees/<people>.rs` data, `text.rs` the rule a player reads), `Order::PursueMission { chapter, route, city }`, `Player::missions`, `PlayerView::missions`, `VpSource::Mission`, `Event::MissionBegun` / `MissionCompleted` / `MissionLost`. Switch: `RuleExperiments::missions` (off by default, Standard games only, never Blitz). How to write a tree, and the limits a test enforces: `docs/design/missions/README.md`.

**What changes with the switch on.** Age cards still turn up a World Age but can't be paid and score nothing (`objectives::price_now`, `pay_blocker`). The standalone faction goal scores nothing (`goals::switched_off`). World wonders and captured original capitals score as usual. The VP target, the public race and the ten-turn hold do not change.

**The tree.** Each people has three branches of four chapters, 12 missions. VP by chapter: 1, 1, 2, 3 (`CHAPTER_VP`). Chapters open for everyone when the world enters Age 2, 4, 6 and 7 (`CHAPTER_AGE`, read from `objectives::revealed_era`). A mission also needs the one above it in its branch to have been done once, unless its tree has goals.

**Goals (Switzerland only, rules 179, #3520).** `Tree::goals` gives each mission a `Goal`: a sentence saying why, what opens it (`Needs::All` or `Needs::Any` of other missions, `Slot::needs`) and a `Prize`. Every other people's `goals` is empty: three straight branches, no prizes. The Swiss tree:

| Mission (chapter, branch) | Opens after | Prize |
| --- | --- | --- |
| Open the pass (1, 1) | start | Roadworks |
| Win foreign trade (1, 2) | start | 300 Gold |
| Swear the oath (1, 3) | start | 2 Reisläufer |
| Bridge the gorge (2, 1) | Open the pass | Mill |
| Mint the franc (2, 2) | Open the pass or Win foreign trade | University |
| Hire out the pikes (2, 3) | Swear the oath | 1 Field Cannon |
| Tunnel the Alps (3, 1) | Bridge the gorge and Mint the franc | Factory |
| Master the watch (3, 2) | Mint the franc | 800 Gold |
| End the civil war (3, 3) | Hire out the pikes | 2 Riflemen |
| Become the crossroads (4, 1) | Tunnel the Alps | 650 Gold |
| Hold the world’s gold (4, 3) | Master the watch and End the civil war | Stock Exchange |
| Keep the world’s peace (4, 2), the finish | Become the crossroads or Hold the world’s gold | 1,000 Gold |

`missions::award` hands the prize over in the mission's city at the end of the turn it is first done, never again (`again`), and losing the city does not take it back. No technology is needed. A building the city already has (or its upgrade), or units with too few free tiles within 2 of the city, pay the full Production cost in Gold instead. A prize building still needs its strategic resources to work. Only the empire's own team sees the prize in the turn's events.

**Beginning.** Name one of your own cities that fits every site (`city_blocker`). A city in resistance can't host. One mission at a time in each branch and in each city, so at most three at once. A chapter 3 mission whose city was lost and the chapter 4 mission below it can both be open; beginning one while the other is under way is refused (`city_blocker`). A city that already has a building, a road, Walls, improvements or the population a mission asks for keeps that part as done; every mission also has a part that starts from nothing (a test checks it). The order costs nothing.

**Counting.** New effort counts from the turn it begins (`fresh_record`, `count`, `progress`):

- Runs (`Garrison`, `Peace`, `Abroad`) go back to 0 when a turn fails, until they reach their target; then they stay done.
- Totals (`Work`, `Conquer`, `Found`, `Camps`, `Repel`, `Raid`, `Gift`) only go up. Barbarians count for `Repel`, and only enemies your own units or cities fought that turn (`fought`). Taking back your own city is not a conquest, one city counts once, and a Celtic sack counts. `Gift` counts Gold sent as a gift (`Order::GiveGold`) to another team, never Gold paid in a deal, which buys something.
- The rest are read from the board at the end of each turn and must all be true on the same turn: population, buildings, Walls, roads, units standing there, friends, Gold above what you had at the start (Gold sent to you as a gift does not count, `MissionRecord::base_gold` rises with it).
- `Muster` counts units raised since the mission began. Units count in or next to the city.
- `Friends` never asks for more teams than are left in the game. Open Borders needs deals switched on, as they are in the app.
- `GreatDeed` is the people's old goal. The Royal Tomb, the Imperial Diwan, the Yam Relay Station and the Walls of Constantinople can be built only while the mission that asks for them is under way (`great_deed_blocker`). Russia's Scorched Earth and the Aztecs' New Fire are in no tree. A great deed done once stays done when its mission is begun again. Stopping or moving the mission drops unfinished work on it (`drop_great_deed`): the tomb's turns and Sparta's retired veterans.

**Scoring.** All deeds done at the end of a turn completes the mission. Chapters 1 and 2 score for good. Chapters 3 and 4 score while you hold their city: lose it and the VP go, take it back and they return. A captor gets no VP from it. Byzantium pays double for a city that holds such a mission's VP (`buy_city`). A goal's own city (Colonia, Diwan, tomb, Yam Relay Station) holds no VP by itself here and does not double. A mission whose great deed stands in a city (Rome's Colonia, the Diwan, the Station, the tomb) is tied to **that** city when it completes, not to the one it was begun in (`goals::standing_city`). A lost one may instead be done again in another city.

**Moving and losing.** Giving the order for another city starts the mission over there. Giving it with no city stops it. A chapter 3 or 4 mission begun again elsewhere and then given up stays tied to the city it was completed in (`MissionRecord::done_in`). Losing the city before the mission is done ends it.

**What rivals see.** Which mission you are on and which you have done, and its city if they have explored the city's tile. The same holds for the turn's events: a completed or lost mission reaches every empire, but without the city's name to an empire that does not know the city (`event_visibility`). Never your progress. A teammate sees everything.
