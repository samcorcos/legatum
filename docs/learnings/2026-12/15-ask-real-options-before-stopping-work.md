# Offer the real options before recording a stop (2026-12-15)

On 2026-12-14 an agent asked the maintainer, through two answer buttons, whether to keep Hard Rome's AI campaign stopped. The only other button was "Restart Rome zero-base". The maintainer picked "Keep Rome stopped", and the stop was written into `legatum-design` and used to oppose a new Rome draft (#1891). A day later the maintainer said they wanted Rome to keep getting better and had not meant to end the campaign (#1049).

Lesson: before an answer becomes a recorded decision that blocks future work, the question must name what each choice stops and include the option the maintainer most likely wants (here, "continue with new genes under the usual merge bar"). Treat a stop that came from a narrow pair of buttons as tentative, and say in the recorded line what was asked.

## Finding the design doc

The same session failed to log decisions because the design doc's link was not in the repository. The fix (issue 1907) moved the doc into the repo: `docs/design/design-doc.md`, with the decisions log in `docs/design/decisions/` (one new file per decision). The old Claude Doc is frozen. Importing it showed why a private doc drifts: it collected personal details, machine names and spending figures that a public repo must not hold. Name people by role from the start.
