# A nightly loop learns from the day's work (2026-12-31)

**Decision (maintainer).** Every night, check what was merged in the last 24 hours. Look for principles and rules worth adding, and for things elsewhere in the game that the changes left out of date. Have the result attacked by a reviewer and keep it concise. "If they're obvious and you think this is clearly aligned with what we should do, you can merge them yourself. If it's something where you're not so sure, you can prompt me for a thing that I can check." It runs at about 3 in the morning, when the servers are least busy.

**Why.** The maintainer kept giving the same corrections. A lessons step at the end of each feature was considered first. It was dropped because the agent finishing a feature rarely sees what is wrong with it: the one that built the caravans reported that they "shrink at the gates" as a success. A loop that looks across a whole day can see the same correction arriving in several features.

**What it does not change.** Merging still needs a reviewer from another model family, and the human-only paths stay human-only. A principle merges without the maintainer only when it says no more than their own quoted words.

The prompt is [daily-lessons.md](../../../ops/loops/daily-lessons.md).
