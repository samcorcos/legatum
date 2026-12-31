# 31 December 2026: The shared AI progress log is closed (#4557)

`plans/ai-war-progress.txt` takes no new entries and is kept for history. Each AI landing or failed attempt adds its own file in `docs/status/ai-landings/` ([decision](30-one-file-per-ai-landing.md)), and nothing goes in a shared log. Other lessons from AI work go in `docs/learnings/`.

**Why.** Sessions that touched AI work were asked to add a line at the end of the same file, so two open pull requests could conflict there even when their code did not. The later one then needed a new commit, new reviews and another full CI run.
