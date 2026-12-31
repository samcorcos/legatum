# A daily loop learns from the day's work (2026-12-31)

**The maintainer's suggestion.** Check once a day what was merged in the last 24 hours. Look for principles and rules worth adding, and for things elsewhere in the game that the changes left out of date. Have a reviewer attack the result and keep it concise. "If they're obvious and you think this is clearly aligned with what we should do, you can merge them yourself. If it's something where you're not so sure, you can prompt me for a thing that I can check." They left the strategy to the lead, and asked for the start time to come from an analysis of when the server is least busy.

**What the lead chose, and why.**
- **A daily loop, not a step at the end of each feature.** The agent finishing a feature rarely sees what is wrong with it: the caravans' pull request listed their shrinking at town gates as part of the design. A loop that looks across a day can see one correction arriving in several features.
- **It starts from the maintainer's corrections,** and then reads the merges. Most merges teach nothing.
- **It does not replace looking at a change before it merges** (#4533).
- **6 in the morning, Pacific time.** From 25 to 30 December the server's CPU was 45% busy on average in that hour, the lowest of the day, against 71% at 3 and 81% at 11. It varied from 7% to 85% between days, so measure again if the loop is slow.

**What it does not change.** Merging still needs a reviewer from another model family, and the human-only paths stay human-only. A principle merges without the maintainer only when it says no more than their own quoted words.

The prompt is [daily-lessons.md](../../../ops/loops/daily-lessons.md).
