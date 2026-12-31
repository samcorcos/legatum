# 2026-12-31: The strongest AI level is called Normal, not Hard

Issue [#4760](https://github.com/samcorcos/legatum/issues/4760).

**What the maintainer said:** "It should just be called normal going forward [...] Do a thorough sweep because that could cause confusion."

**Decided:** the code, the simulator, the current docs, the skills and the agent briefs use the names on screen. Only stored text keeps the old names.

| On screen | In the Rust code | `legatum-sim --difficulty` | Stored text |
| --- | --- | --- | --- |
| Normal (the default) | `Normal` | `normal` | `"Hard"` |
| Easy | `Easy` | `easy` | `"Normal"` |
| Very Easy | `VeryEasy` | `very-easy` | `"Easy"` |

**Why:** the lobby already used the new names, but code and docs were one step off, so "Normal" meant one level on screen and another in the code.

**Why the stored text stays:** saves, tapes, online rooms, uploaded games and the remembered lobby choice already contain it. Changing it would stop old games from loading or change their state hashes. The app turns stored names into screen names in `app/src/lobby.ts::LEVEL_LABEL`.

**Commands:** `--difficulty hard` still works as an old name for `normal`. `--difficulty normal` now means the strongest level. Before this change it meant today's Easy, so an old command with `normal` or `easy` runs a different level now.

**Old records:** learnings, decisions, reviews and simulation results from before this date keep the words they were written with. In them, Hard is today's Normal, Normal is Easy, and Easy is Very Easy.

This replaces the "Names" part of [Easy and Normal are the Hard AI with handicaps](30-easier-ai-handicaps.md), which said the old ids stay in the code. The rest of that decision stands.
