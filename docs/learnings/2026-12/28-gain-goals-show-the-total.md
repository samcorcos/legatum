# A goal counted from a hidden start needs its total on screen (2026-12-28)

The Gold savings deed read "Have 150 more Gold than when the mission began", 0/150. The maintainer had 160 Gold and could not tell what to reach: `MissionRecord::base_gold` was never shown, and 0/150 looks wrong beside a treasury of 160. `DeedProgress::total` now carries the real figure and the one to reach, and the card says "Have 310 Gold in your treasury", 160/310.

A sweep for the same fault found two more in missions. "Grow the city by 3 population" also counts from a hidden start, and now says "Grow the city to 9 population", 7/9. A great deed that counts something (tomb turns, veterans retired, foundries, wild camps, surplus Food, the Swiss reserve) showed no figure at all, and now shows its count. Age cards and faction goals already show real totals.

`have` and `need` still count the gain, so the AI, the order of cities and the mission's percent are unchanged.
