# Players' games get a thorough review every night

On 2027-01-01 the maintainer asked for the analysis of players' uploaded games to run as its own daily loop, with its own report, separate from the daily lessons loop ([#5217](https://github.com/samcorcos/legatum/issues/5217)).

- **Which games:** six players, every AI at Normal, and at least 10 turns. Someone who reached turn 10 meant to play, and what made them stop early is worth knowing.
- **How deep:** it grows with the length of the game. Someone who played 100 turns or more was committed, so those games get a full study.
- **What to find out:** whether the AI decided well, which bad decisions the player did not notice because the screen was unclear, and what the advisor could have said.
- **Who reviews:** one strong model per game, several at once, on whichever account has the most allowance left. An earlier version used a small model for a quick look at each game, and little was learned.
- **No hourly check-in:** a run ends the same night, and each finished reviewer wakes the lead.

It replaces the daily upload pass of Loop 1, which took at most five games and had stopped in December. It also replaces the quick review job on the maintainer's Mac, which the maintainer had turned off the same day. The prompt is [game-analysis.md](../../../ops/loops/game-analysis.md).
