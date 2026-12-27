## 2026-12-27: A mission that refuses a city that is "too good" can close its whole branch

- Cause: mission trees (#3430) refused a city that already had the building, improvements or population a mission asked for, so that nothing could be finished by what an empire already owned. Buildings unlock an Age or two before their chapter opens, so normal play fills every town first. Nothing can be demolished, so the mission could never begin, nor any below it.
- Evidence: in the first full simulated game (seed 3430, six Hard AIs) every qualifying Swiss mountain town already had a Market when The stone arch opened, and four missions stayed locked all game. A critic had found the same for missions in the capital. A town of 6 people or fewer no longer existed by the Machine Age either.
- What changed: what stands there already counts as done, and a test requires every mission to have at least one deed that starts from nothing. Size limits on towns rise with the chapters.
- Lesson: in a chain of goals, check each condition for "can normal play make this impossible for good?", not only "can this be reached?".
