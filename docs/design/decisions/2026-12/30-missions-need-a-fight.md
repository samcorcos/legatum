# 2026-12-30: Missions need a fight, and name the city

Issue [#4022](https://github.com/samcorcos/legatum/issues/4022), pull request [#4187](https://github.com/samcorcos/legatum/pull/4187). Rebuilds the 13 mission trees.

**What the maintainer asked for:** a win with no fighting at all should not be possible; more missions about war, though not all; missions that name real cities ("take these two cities from the Celts") and change by themselves when the map does; trees with more flavour that could belong to nobody else; peaceful missions stop giving units.

**Decided**

1. **At least 7 of the 16 missions in every tree need a fight with a rival empire.** 16 minus 7 is 9, and a win needs 10. Only taking a city and destroying a rival's units count. A test enforces it. *(Amended 2027-01-02 for Byzantium: buying a named rival city counts for buyable `Take` missions, leaving Byzantium 4 combat-only missions while #4191 still blocks a peaceful win; see [`2027-01/02-byzantium-buys-count-for-take.md`](../2027-01/02-byzantium-buys-count-for-take.md).)*
2. **`Take` names real cities by a rule printed on the card:** the nearest to the mission's city that fit, from what the empire knows. It names two more than it needs (one of three, or two of four), and any of them counts. The first version named exactly what it needed; in 1,000 Hard games fewer than 1 in 5 of those missions were finished, because one walled or far city stopped them. A name stays until the city is destroyed or belongs to somebody else. It is public, and its owner is told. We chose the nearest city because the player can check it on the map, and a fixed name because a target that moves cannot be planned for.
3. **No farming.** One capture (or, for Byzantium, one city purchase) counts for one mission, one city counts once in each War, and one destroyed unit counts once. The empire's own army has to do it, except Byzantium may buy a named city when the terms are `Taken`, `Hold`, or `Keep` (see [`2027-01/02-byzantium-buys-count-for-take.md`](../2027-01/02-byzantium-buys-count-for-take.md)). A city that falls or is bought on the turn the mission begins does not count.
4. **Five terms** (Taken, Hold, Keep, Return, Triumph) so a mission works with occupation and a peace settlement. At most two Keep in a tree, because kept cities unite the neighbours.
5. **A pair opens to everyone one Age later.** Before, one mission of each pair had to be possible for any empire on any map. That allowed only building and waiting, and it is why the trees read alike. The last pair still needs one of chapter 7.
6. **No two peoples share a set of deeds**, across all 208 missions. A test enforces it.
7. **Units are prizes for fighting missions only.** The rest give a building or Gold (Food for the Inca).
8. **A mission to destroy units names a class or a place, not both.** With both, almost none of an empire's fights counted (a winner destroyed about 235 rival units in a game and still failed them).
9. **In nearly every Age one mission needs a fight and the other does not.** At most one Age in a tree has two that fight. In 200 Hard games, an empire finished at least one of the pair in 38% of the Ages where both needed a fight, against 68% where one did, and games ran long. After the change 183 of 200 games ended on VP, up from 156, and the average fell from 363 turns to 323.
10. **The source files no longer list each mission's trade-off.** Those lines repeated the deeds and went stale with every change of number.

11. **Every difficulty pays the Gold its own missions ask for.** Only Hard did, so on master no Normal or Easy game was ever won on VP.

**Measured before merging** (six players drawn from all peoples, hosted benchmark, master against this branch):

| | Master | This change |
|---|---|---|
| Hard, 2,000 games (seeds 1100001 and 1210001 on): average length | 268 turns | 288 turns |
| Hard: games not won on VP or capitals by turn 500 | 0% | 2.4% |
| Hard: best people's win rate over the worst's | 5.2 | 2.3 |
| Hard: wins without destroying a rival's unit or taking its city | not recorded | 0 |
| Normal, 400 games: average length, games that reach turn 500 | 500 turns, 100% | 295 turns, 4.5% |
| Easy, 400 games: average length, games that reach turn 500 | 500 turns, 100% | 328 turns, 11% |

- On Hard an empire finishes 36% of the missions to destroy units that open to it, 14% of those to take a city and 51% of the rest. Cities taken a game stay at about 13.5.
- Single runs of 1,000 Hard games gave spreads from 1.9 to 2.7, so a run of 1,000 is too short to judge one.
- **Still short of the goal:** the spread should be 1.5 at most. The Inca win 26% of the games they play, the Byzantines 12% and the Celts 11% (#4294). On Normal it is 9.8 and on Easy 13.4 (#4284).
- **Accepted:** games are about 20 turns longer, inside the 250 to 300 we aim for, and about 1 in 40 on Hard now runs to the turn limit.

**Studied:** mission files of Europa Universalis IV for the Teutonic Order, the Mongols, Portugal, Byzantium and Ethiopia. We took: fix the target when the mission opens and print the replacement rule; give a conquest a use; make the two branches different methods; let peaceful missions prepare the next war.

**Left out:** claims that waive conquest points (they would weaken the rule that unites neighbours against an aggressor), three-way peace talks, a league treasury, moving a capital by order, named heroes, contracts to be paid for a war, and missions that change with every nearer city.

**Not decided here:** an empire can still win without fighting if every other empire's capital falls to others, or by the turn limit. That needs a rule of its own: `30-every-win-needs-a-fight.md`.
