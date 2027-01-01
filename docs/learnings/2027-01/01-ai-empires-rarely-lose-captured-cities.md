## 2027-01-01: AI empires lose few of the cities they capture, and a relief unit doesn't pay for itself

Issue #4919, a diagnosis with no code change. Master's AI played every empire for 30 turns in 39 checked-in positions. Each loss of an occupied city was then replayed with changed orders and three sets of enemy replies.

- **Few are lost.** The AI captured 106 cities and lost 13 of them again by force. Another 38 became its own, by Peace or because the old owner was gone, 21 were given back in a Peace, 7 were razed, and 27 were still occupied when the run ended. The high losses in [the war goals trial](01-war-goals-take-cities-but-do-not-keep-them.md) are not what the AI empires do in their own wars.
- **Most fell to attackers the owner could see.** With two cities occupied from the start, 15 were lost. The last blow was melee in 7, aircraft in 6 and a distant gun in 2. Only one city fell to aircraft whose base the owner didn't know about. In the war goals trial the attackers were often unseen.
- **Most losses could not be prevented.** The best single change, two units ordered into the city every turn from its capture on, kept 5 of the 12 cities that fell again without it. Fighters on guard kept 1 of 12, and promoting or upgrading the garrison kept none.
- **Relief costs captures.** Used as a rule while an enemy is within four tiles, it cut losses from 44 to 28 over 180 runs, but the AI also took 27 fewer cities (293 to 266). It did not end with clearly more cities.
- **Walls and swapping the garrison are not options.** An occupied city can't build or buy Walls, and its garrison can't leave until Peace.

Check how often the AI's own play has a problem before fixing it in the AI: a trial that gives one seat different orders can create the problem. Plan, harness and turn-by-turn logs: `git fetch origin refs/evidence/4919`, then `git show FETCH_HEAD:README.md`.
