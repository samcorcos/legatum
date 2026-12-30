# 2026-12-30: Opus 5.6 instead of Fable

- **Decision (user, 2026-12-30):** "dont use fable, use opus 5.6. we shouldnt erally use fable for much of anything anymore. please update the docs. opus 5.6 is arguably better and way cheaper for just about all tasks".
- **What changes:** Claude Opus 5.6 does the work the docs gave to Fable: diagnosis, audits, design research, design reviews, blind judging, reviews of the #2309 performance work and the performance supervisor. Fable is used only when the user asks for it by name for a task.
- **What stays:** Sonnet remains the default for routine implementation. Opus and Fable are one model family, so the review-independence rules do not change. The `design-review:fable` label still exists; an issue that carries it gets an Opus 5.6 design review.
- **Replaces:** the 2026-11-11 allowance for diagnosis and audits, the 2026-11-22 choice for the performance supervisor, and the 2026-12-20 choice for #2309 reviews.
- **Why:** cost and quality, in the words above.
