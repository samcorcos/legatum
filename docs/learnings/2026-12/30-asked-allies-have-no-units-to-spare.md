# Asking an AI ally for a second front rarely brings one

Date: 2026-12-30
Issue: [#4078](https://github.com/samcorcos/legatum/issues/4078) (full result and method in the [proposal](https://github.com/samcorcos/legatum/issues/4078#issuecomment-8235618458))

**Question:** if a player could ask an AI ally to open a second front, would today's AI do anything it wouldn't do anyway?

**Answer: almost never.** In 59 shared wars from recorded human games where the player was visibly fighting, asking brought at least two more of the ally's units to the front in 4 (7%): 2 of 13 with an Easy ally, 2 of 12 with a Normal ally, 0 of 34 with a Hard ally. The bar set beforehand was 25%.

- **Why Hard fails:** `allied_pinning` runs late in `military.rs` and takes only units nothing else wanted. In 21 of the 34 Hard wars there were never two free units, even when units could leave cities under no threat.
- **Sending a squad is not the same as helping:** of 82 requests that sent one, 51 ended the same as without asking, 20 gained one unit, 5 gained two or more, and 6 lost units.
- **Dead end:** opening the existing search to requests, with a named city and a longer reach, is not enough. An asked ally would have to compare the attempt with its other plans and set units aside before routine duties take them.

**Method:** a test-only prototype played the same position for 8 turns with and without the request, at the first turn the player could ask. The AI started without its memory of earlier turns, and most positions came from older rules, so treat the levels as rough.

**Gotchas for the next check:** full game states from old recordings load on the current engine for some games and not others, whatever their rules number, so try each one. The four checked-in human games keep only the human's orders and can't be used for this.
