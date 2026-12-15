# Offer the real options before recording a stop (2026-12-15)

On 2026-12-14 an agent asked the maintainer, through two answer buttons, whether to keep Hard Rome's AI campaign stopped. The only other button was "Restart Rome zero-base". The maintainer picked "Keep Rome stopped", and the stop was written into `legatum-design` and used to oppose a new Rome draft (#1891). A day later the maintainer said they wanted Rome to keep getting better and had not meant to end the campaign (#1049).

Lesson: before an answer becomes a recorded decision that blocks future work, the question must name what each choice stops and include the option the maintainer most likely wants (here, "continue with new genes under the usual merge bar"). Treat a stop that came from a narrow pair of buttons as tentative, and say in the recorded line what was asked.

## Finding the design doc

The same session failed to log decisions because the design doc's link is not in the repository (deliberately: it is private). It is still reachable: the doc is a Claude Doc, and every Doc is also an artifact, so `list_artifacts` with the query `design` finds it (its artifact title is "Untitled 4X — Design Doc"; the doc's own heading reads "Legatum — Design Doc"). Read it with the Docs connector; the decisions log is the table under the "Decisions" heading, oldest row first, so new rows are appended (date · decision · why, with PR and issue numbers).
