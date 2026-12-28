# 2026-12-28: Mission fixes after the second design review

Agents' choices after a design review of [PR #3522](https://github.com/samcorcos/legatum/pull/3522), open to the maintainer's playtest. Simulated in [the report on the final trees](../../../sim-results/2026-12-28-final-mission-trees.md), before the rules under "Added later the same day". Changes `27-two-missions-each-age.md`.

- **No mission's named prize is the Gold it asks for.** After gifts and savings were cut by 30%, seven missions gave more Gold than they took. A mission that asks for `Gift` or `Treasury` now gives a building or units, and a test checks it. It can still pay some back: a building prize pays its cost in Gold when the city already has the building. India's 2-1 asks for 100 Gold and could pay 200. We accept that for the beta.
- **Rome's Colonia moves to the Medieval Age** (2-2, "Settle among enemies"), still for a level 2 veteran. In the Machine Age little land is free beside a rival: 7 of 300 AI Romes finished it there. Its VP are now for good, because missions are held only from the Industrial Age on. "Sail in winter" takes its place at 5-1, with the Stock Exchange and 350 Gold in gifts.
- **Rome's 1-2 asks for a new city** in place of growth. Gracchus gave land to the poor, and Rome founds with its veterans.
- **Egypt's 1-1 asks for growth, not farms.** In the 1,000-game run 161 of 432 AI Egypts finished it within five turns of beginning, because the town already had most of it.
- **Egypt's tree makes it grow, and gives no Gold.** Over 1,000 paired seeds Egypt won 23.4% without missions and 33.3% with them, but 24.9% with the Celts' tree ([report](../../../sim-results/2026-12-27-egypt-missions.md)). An Egyptian city that grows builds nothing, so 4-2, 5-1 and 6-1 now ask for growth in place of a road, a road and saved Gold. Prizes of 450, 900 and 1,200 Gold became a Knight, a Field Cannon and a Hunter-Killer, because Gold still buys things in a city that is growing. The report's other idea, that Gold can't buy buildings in Egyptian cities, would change standard games too, so it needs its own issue and test.
- **Choices in place of routine:** the Inca's 1-2 founds a city, Germany's 3-2 fights off enemies and India's 5-2 needs a friend. India's 1-1 starts in a tiny town that must also grow.
- **Less pure waiting:** Switzerland's 2-1 needs a town 4 tiles out, the Celts' 7-2 also raises three units, and India's 4-1 grows in place of a road. The review proposed fighting for the Celts, but that would have closed the pair to some empires.
- **Swapped gifts count for nothing.** Gold a rival team gives your team comes off what you gave that team. Three teams passing Gold in a circle still each count it, and so does Gold returned in a deal.
- **The limits for waiting match the trees:** 8 turns of a project, 10 of a garrison, 14 of peace.

**Added later the same day**, from the third review:

- **An empire without a capital still has a home for its missions.** Only a new city is ever made capital, so losing the capital once shut every mission that names it, often even after retaking it. Mission rules now use your capital, else your own first capital if you hold it, else your largest city. The refusal and the card name that city. A road already joined to one home stays done when the home changes.
- **The city that holds a mission's wonder or great deed may always take that mission.** The work can't be moved or built twice, so a site rule that stopped fitting shut it for good.
- **Saves carry the edition of the mission trees.** Earlier previews used the same rules number with other deeds, so their progress would be read as something else. Those missions games are refused; games without missions load. We chose this over raising the rules number, which would refuse everyone's saves.
- **The Inca get Food where a prize would pay Gold**, by the rule used everywhere else.
- **The player's own build orders are never dropped or copied for a mission.** Its work runs ahead of them, even ahead of a full queue of 50.

**What would change our mind.** Rome still rarely founding the Colonia, or rivals never contesting it. Then try 4-1, where it would be held. Result: Rome finished it in 32 of 300 games (11%). It stays at 2-2 for now.
