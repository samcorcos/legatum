# 30 December 2026: One file per AI landing (#4322)

Each AI landing or failed attempt adds its own file, `docs/status/ai-landings/<YYYY-MM>/<DD>-<slug>.md`. `docs/status/state-of-the-ai.md` keeps the overview, and its rows change only when they stop being true.

**Why.** Every landing used to insert a line at the same place on that page, so open AI pull requests conflicted even when their code did not. #4281 lost an approval on 2026-12-30 to a conflict on that page alone. Decisions, learnings and rules changes already use one file each.

**Not done: keeping approvals when only master moved (#4323).** A replay showed that it would have saved 1 of 110 repeat reviews. See [the measurement](../../../learnings/2026-12/30-keeping-approvals-saves-little.md).
