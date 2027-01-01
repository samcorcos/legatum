# The game moves from tactics to grand strategy (2026-12-31)

**The goal (maintainer).** "Gracefully transition over the course of a game from tactical stuff into grand strategy." The [Empire view](31-zoom-out-to-the-empire-view.md) is "the entry point to start nudging people towards that".

**Decided by the maintainer:**

- **It starts tactical.** Then the Empire view opens, and the player does more and more there, until they are "spending most or even all of your time in the empire view. And you never noticed that the game cut over."
- **By the end, the whole game is grand strategy.** "It should almost feel more like hearts of iron." "There's no tactical anything. It's all at the grand strategy level."
- **War moves up too.** "The activities of individual units are now less important and you're doing a campaign against this city." A playtester was giving 10 to 20 separate attacks every turn, and it became tedious.
- **About 10 clicks and decisions a turn is the most the game should ask for.** "We could say something like 10 per turn is the goal in terms of clicks and decisions, is the maximum, and they should be new and diverse as the game progresses." Founding another city and queueing the same farms, granary and walls again is not a new decision.
- **Success is measured by where the player's time goes** as the game progresses.
- **It will take several tries.** "We're going to have to iterate a little bit as we go."

This adds a number and a measure to Principles 1, 3, 6 and 7 of the [Principles of Empire Management](../../principles-of-empire-management.md). It does not change them.

**Chosen by the agent, open to his correction:**

- **New work that repeats every turn must replace older repeated work,** or show that turns stay within about 10. A rare choice, such as a treaty term or a mission, needs no trade.
- **Moving up is never forced.** A player can still order one unit or one city in any Age (Principle 5). The change is that the game stops asking them to.
- **Clicks and decisions are counted separately.** One decision can take several clicks. Report both for each turn, by Age and by kind (city, unit move, attack, trade, diplomacy, mission), with the median and the 90th percentile. An average would hide the turns with 20 attacks.
- **Time is split by view:** the share of each turn spent in the Tactical and Empire views. The Empire view's share should rise steadily from the Medieval Age, when it opens. A sudden jump would mean the player noticed a cut-over.

**A sketch of the arc.** The agent drew it and the maintainer agreed the same day: "We got exactly the right idea." Nothing here is an unlock schedule. Ages are only a rough guide to when most games get there: a province starts with a sixth city, not with an Age.

| Roughly when | The player mostly decides | The game no longer needs to ask about |
| --- | --- | --- |
| Early (Ancient, Classical) | Each unit, each build, where to settle, the first missions | Nothing yet |
| Middle (Medieval, Renaissance) | Trade, treaties, missions, what a new province is for | Economic builds in the cities after the first five |
| Later (Industrial, Machine Age) | Which city to take or hold, and with which army | Moves and attacks of units on a campaign |
| End (World War on) | Which wars and alliances, how to win, what the economy serves | Ordinary orders to single units and cities |

He added:

- **Settling fades by itself.** The map fills up at around turn 100 to 150. After that it is "no longer your number one priority", though a player may still add a city.
- **Unit orders stay by hand for a long time,** "at least the 1st roughly 150 turns", and then shift toward campaigns.
- **In the Empire view you set a goal for a war or a front.** "[Y]ou really just like set a goal. And then your unit should figure out how to intelligently go after that." Campaigns (Beta) is the start of this, and "we would like to figure out how to make this work".

The last row has no design yet for units outside a campaign, aircraft, training units, Walls, or buildings that need a strategic resource.

**What exists.** Provinces (Beta) choose the economic builds in cities after the fifth. Campaigns (Beta) move up to ten combat units to take or defend one city. Both are off by default. *(Later the same day provinces [became the rule in every game](31-provinces-standard.md). On 2027-01-01 Campaigns (Beta) was [removed](../2027-01/01-campaigns-removed.md); the goal above stands.)*

**What is known.** One two-player game on 2026-12-31 had a median of 2 to 4 submitted orders a turn for each player up to turn 67, and never more than 6. That game stops before the late game, and submitted orders leave out many clicks. The in-game click counter skips online games and does not count attacks separately. So clicks in late turns have not been measured. Orders have: in one recorded human win the median rose from 3 a turn (turns 146 to 170) to 32 (turns 296 to 307), and the median for units and aircraft in those late turns was 27 (`tools/sim/fixtures/human-games/air-germany-preflight.json`). The maintainer on turn 67: "The game never really gets boring by that point."

**The first five cities may join provinces later.** Until now they were always run by hand ([decision](29-provinces-after-five-cities.md)), which does not fit an end game with nothing tactical in it. The agent suggested allowing it from the Industrial Age, as the player's choice. The maintainer: "sure, that seems fine to me."

Issue: #4798.
