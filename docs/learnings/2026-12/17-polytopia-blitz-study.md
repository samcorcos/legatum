# Polytopia fits a whole 4X arc into 30 turns; one Legatum era does not (2026-12-17)

> Blitz was removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). The findings about Polytopia stand; the plans for Blitz are history.

Play study for Blitz (issue 2188): three full Polytopia games, logged turn by turn. Full write-up and logs: `docs/research/polytopia-blitz-study.md`.

- A 30-turn Perfection game went from 1 city to 9, from 2 stars a turn to 36, and through all 25 techs. The short game feels complete because the whole arc fits, not because a slice of a long game was cut out.
- The levers: every purchase lands the same turn, one small currency, free expansion by walking onto villages (fifth city on turn 7), tech prices that rise with each city, a 25-tech tree where nothing goes out of date, and a 256-tile map.
- One Legatum era holds 5 or 6 of 50 techs and the first Settler lands around turn 18. "One era of standard Legatum under a turn limit" would have about five research decisions and little expansion, so it would not feel like Polytopia.
- Perfection is a score attack. The end screen's star rating and personal best are the opponent; the bot is an obstacle.
- Four tribes on the same 256-tile map halved the cities, income and score of the two-tribe game and brought fighting from turn 11. The bots fought each other until turn 24, then all three were at war with the leader for the last six turns and took its capital on turn 29, which could not be retaken before the limit.
- Method that worked: a cheaper model plays by screen taps on the Android emulator and logs every turn against a fixed question list; Fable analyses the log. Sonnet played too passively to be useful (2 units in 29 turns); Opus with explicit "expand and fight" guidance gave a usable game, though it still built almost no army.
- A fresh Polytopia install sends New Game into the Boot Camp tutorial with no setup screen; the real modes appear only after that game ends.
