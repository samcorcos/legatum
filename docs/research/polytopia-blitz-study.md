# Polytopia play study for Blitz (2026-12-17)

Study behind issue 2188 (Blitz mode). The maintainer wants a short Legatum game for phones that feels like *The Battle of Polytopia*. Two full games were played on the Android emulator to find out why a 30-turn Polytopia game feels complete, and what that means for Blitz.

The turn-by-turn logs are in `polytopia-blitz-study/` (`game1-log.md`, `game2-log.md`), with the question list the players worked from (`question-list.md`).

## How it was done, and its limits

- A Claude subagent played each game by screen taps and logged every turn. Fable did the analysis from the logs.
- Game 1: the Boot Camp tutorial game (Imperius, 196 tiles, one Easy bot). Played passively; eliminated on turn 29.
- Game 2: Perfection, Normal, Oumaji, 256 tiles, one bot. All 30 turns; won 11,650 to 9,015.
- Limits: two games, one opponent each, both played by an agent that built almost no army. Decision counts are the player's own judgement. Human play time was not measured (the agent took 65 minutes for game 2, mostly on screenshots). Domination mode and games with several opponents were not played.

## What Perfection mode is

- 30 turns, highest score wins. The turn counter (`12/30`) and the live score sit in the top bar all game.
- Setup is six taps from the title screen: New Game, Perfection, tribe, Pick, difficulty, Start. Perfection fixes the map at 256 tiles; you choose only the number of opponents and the difficulty.
- The end screen breaks the score into Army & Territory, Science, Cities, Monuments & Temples and a difficulty bonus, then rates it out of 3 stars against a fixed bar and your own best.
- The other modes are Domination (last tribe standing, no limit) and Creative (pick everything; map from 121 to 900 tiles).

## Why 30 turns feels like a whole game

The whole arc of a 4X fits inside the 30 turns. Game 2, measured:

| At the start of | Turn 0 | Turn 8 | Turn 15 | Turn 25 |
| --- | --- | --- | --- | --- |
| Cities | 1 | 5 | 7 | 8 (9 by its end) |
| Income (stars a turn) | 2 | 13 | 30 | 31 |
| Techs owned (of 25) | 1 | 3 | 7 | 24 |
| Score | 520 | 2,435 | 5,900 | 10,960 |

Six things produce that curve:

1. **Everything bought lands the same turn.** Harvest, train, research and build all take effect at once. There are no build queues and no research timers. Only walking, and capturing a village (enter it, capture next turn), take time.
2. **One small currency.** Stars pay for units (2 to 8), techs (5 to 28) and buildings (3 to 20). Every turn is "what do these stars buy", and the log names something the player wanted but could not afford on almost every turn.
3. **Expansion is free and starts at once.** A new city is a village a unit walks onto. First expansion came on turn 2, the fifth city on turn 7. There are no Settlers.
4. **Tech prices rise with each city.** A tier-1 tech cost 5 stars with one city and 12 with eight. This is the brake on wide play, and the only one.
5. **The tree is small and finishes.** 25 techs in three tiers. Game 2 bought all 25 by turn 25. A tech opens a new option (a unit type, a building, a terrain); it does not replace an older unit, so nothing goes out of date.
6. **The map is small.** 256 tiles for two tribes. The home landmass was full by turn 8, and the other tribe was met on turn 8 (game 1) and turn 10 (game 2).

## What a turn holds

- Decisions per turn in game 2: 3 on turns 0 to 2; mostly 5 to 9 from turn 5 to turn 16; 2 on turn 18 (saving up); 10 on turn 19; 3 or 4 on turns 20 to 23 (buying the remaining techs); 7 to 9 on turns 24 to 28 (building and defending); 2 or 3 on the last two turns. About 250 to 300 actions over the game.
- Many decisions are small either/or picks. Each city level-up offers two rewards (Workshop or Explorer, City Wall or Resources, Population or Border growth, Park or Super unit); game 2 made over 20 such picks.
- Side goals ("Tasks") give the mid-game its shape. Seven are listed with progress (level-5 city 3/5, connect 5 cities, hold 100 stars, no attacks for 5 turns, all techs, 10 kills, find 4 lighthouses). Each completed Task gives a free monument worth 400 points. They produced the real dilemmas in the log: bank stars or spend them, attack or keep the peace.
- Passive play is thin. Game 1's player bought one tech a turn and made 0 to 4 decisions a turn. The density comes from expanding.

## The victory race

- Every tribe's score and city count is on the Game Stats screen from turn 1, including tribes not yet met ("Unknown tribe, 995, 1 city"). A rank badge sits on the bottom bar.
- By score the winner was clear early: game 2's player led from about turn 11 and was 2 to 1 ahead on turn 20. The lead then shrank to 1.3 to 1 in the last five turns as the bot took three cities.
- In Perfection the bot is not the real opponent. The end screen's star rating and "new personal best" are. The mode is a score attack: you play against your own last game.

## What Polytopia does worse than Legatum

- No combat forecast. An attack shows its result only as changed HP.
- Losses are silent. Game 2 lost three cities and at least one unit with no popup or report; the player found each from a score drop.
- The tech tree has no overview. Game 1's player missed half of it until turn 26.

## What this means for Blitz

**The proposal as written will not give this feel.** Issue 2188 proposes one era of standard Legatum under a 30 to 60 turn limit. In Legatum:

- an era holds 5 or 6 of the 50 techs, so a one-era game has about five research decisions; Polytopia's 30 turns hold 24;
- the first Settler is tuned to arrive around turn 18; Polytopia's fifth city arrives on turn 7;
- production and research take several turns to land, so a 40-turn game holds few completed choices per city.

Polytopia does not play one slice of a long game. It plays a whole small game. A Blitz that copies the feel needs the full arc (grow from little to a lot, see the race, finish) inside the limit, and that is a matter of starting state, map size and prices more than of which era is picked.

**Smallest test (recommended first step).** Standard rules, no new mechanics: one fixed era, a small map, three or four empires, a developed start (several cities, an army, the earlier eras' techs), a 40-turn limit, highest VP wins. Then count decisions per turn and completed purchases per turn against Polytopia's 5 to 9. If the count is low, the feel needs pacing levers, and those are rule changes with their own balance cost; that is the point to decide whether Blitz is worth a second ruleset.

**Ideas worth lifting whatever happens to Blitz** (candidates, each needs its own design review):

- An end screen with a score breakdown, a star rating and a personal best. It is what makes a short mode replayable.
- A fixed, visible turn counter and a "Finish Game" button on the last turn.
- Six taps from the title to the first move, with the tutorial as the first real game.
- Side goals with visible progress that pay out a big one-off reward. Legatum's Age cards are the nearest thing.
- An either/or reward when a city grows.

## Questions the study could not answer

- How long a human takes over 30 turns.
- How Perfection plays with several opponents, and whether the leader is still obvious by turn 11.
- How Domination paces without the limit.
- Whether a player who builds an army has more or fewer decisions per turn.
