# 2026-12-31: A historian reviews changes to what the game says about history

**Decided by the maintainer (#4768):** "a historian reviewer, like a realism or historian reviewer, that actually participates in code review and stuff."

`legatum-historian-reviewer` checks a change against `docs/design/arc-of-history.md` and real sources. The gate now requires its PASS for changes to the technology tree and its dates, what things are made of, the missions' stories, the history articles and lore (in the faction sheets, only the lore lines), and that document (`HISTORY` in `tools/gates/check.py`).

**The agent's choice:** balance numbers in `crates/core/src/data.rs` do not call for it. That file changes often, and most of its changes say nothing about history.
