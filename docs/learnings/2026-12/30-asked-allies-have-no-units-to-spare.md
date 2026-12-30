# Asking an AI ally for a second front rarely brings one

Date: 2026-12-30
Issue: [#4078](https://github.com/samcorcos/legatum/issues/4078) (full result and method in the [proposal](https://github.com/samcorcos/legatum/issues/4078#issuecomment-8236003812))

**Question:** if a player could ask an AI ally to open a second front, would at least two more of the ally's units reach the front within 8 turns than without asking?

**Answer: rarely.** In 59 shared wars from recorded human games where the player was visibly fighting, asking did that in 4 (7%): 2 of 13 with an Easy ally, 2 of 12 with a Normal ally, 0 of 34 with a Hard ally. The bar set beforehand was 25%.

- **Why Hard fails:** `allied_pinning` runs late in `military.rs` and takes only units nothing else wanted. In 21 of the 34 Hard wars there were never two free units, even when units could leave cities under no threat. On the first turn those 21 allies had 97 army units: 33 held or stood near a city in danger, 26 were healthy and could reach an enemy city but had another job, and 38 were out of reach, hurt, busy near an enemy, reserved or alone.
- **Sending a squad often adds nobody to the front.** Up to four requests were tried in each war: the enemy capital, the two nearest cities and no named city. Of the 82 that sent a squad, 51 had the same number of units reach the front as without asking, 20 had one more, 5 had two or more, and 6 had fewer. This counts units that got there. It says nothing about losses or who won.
- **Dead end:** opening the existing search to requests, with a named city and a longer reach, is not enough. An asked ally would have to compare the attempt with its other plans and set units aside before routine duties take them. On the first turn, 10 of the 34 Hard wars (29%) had two healthy units in reach that already had another job. That is a count for one route, not a limit: one free unit and one reassigned unit could also make a pair, and units can become free later.

**Method:** a test-only prototype played the same position for 8 turns with and without the request, at the first turn the player could ask. The AI started without its memory of earlier turns, and most positions came from older rules, so treat the levels as rough.

**Gotchas for the next check:** full game states from old recordings load on the current engine for some games and not others, whatever their rules number, so try each one. The four checked-in human games can't be used for this: they have no full game state for the turns when the player could ask.
