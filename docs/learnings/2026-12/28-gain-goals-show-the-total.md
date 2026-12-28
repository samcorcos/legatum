# A goal counted from a hidden start needs its total on screen (2026-12-28)

The Gold savings deed read "Have 150 more Gold than when the mission began", 0/150. The maintainer had 160 Gold and could not tell what to reach: `MissionRecord::base_gold` was never shown, and 0/150 looks wrong beside a treasury of 160. `DeedProgress::gold` now carries the treasury and the total, and the card says "Have 310 Gold in your treasury", 160/310. `have` and `need` still count the gain, so the AI, the order of cities and the mission's percent are unchanged.
