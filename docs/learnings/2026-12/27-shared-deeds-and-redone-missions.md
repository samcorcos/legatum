# Mission trees: two ways a mission pays for nothing

2026-12-27, design review of the mission trees (#3430).

- **An empire-wide deed counts for every active mission.** Germany's three chapter 3 missions all asked for Gold in the treasury, so one hoard finished all three. Two missions of the same chapter may not share an empire-wide deed; `every_tree_can_be_played_and_fits_its_card` checks it.
- **Doing a finished mission again must not move it.** Beginning a lost chapter 3 or 4 mission in a new city and then giving up left the record "done" in the new city, which then scored with no deeds. The record now remembers the city it was completed in (`done_in`).
- **A deed that needs a rival's consent can be refused for free** (Open Borders, an Alliance, land to stand on, Peace). Three trees had such a deed in every branch. One branch of each tree now has none.
