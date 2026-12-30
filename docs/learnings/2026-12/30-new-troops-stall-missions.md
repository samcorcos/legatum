## 2026-12-30: A mission that asks for new troops is often impossible for many turns

From tuning the mission trees (#4022), 16 traced six-player Hard games.

- **Cause:** `Muster` counts only units of the empire's current era or later (rules 189). Each time an empire enters an era, the units it can train stop counting until it researches that era's unit of the class. In 58% of the turns an AI city waited on a `Muster` deed, no unit it could train would count.
- **Effect:** when the AI was taught to rate these missions higher, it began many more and still finished almost none. They filled one of its two places, and games went from 323 turns to 371 (200 games, same seeds; that comparison also includes a merge from master).
- **Rule for new trees:** ask for new troops only in the Classical Age, or ask for one unit. The class must be one the people can train early in that Age.
- **Measure stuck Ages, not only missions.** For each people and Age, count the empires that finish at least one of the pair. The Ages below 20% matched the peoples that won least, which a table of single missions did not show.
