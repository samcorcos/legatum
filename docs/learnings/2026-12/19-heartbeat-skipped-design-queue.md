# Heartbeat runs skipped the design-review queue

2026-12-19. Cloud heartbeat runs (Sonnet, about two minutes each) reported "Open issues: none were actionable" while two `needs-design-review` issues waited, one of them for hours. The duty existed only as the last clause of a long priority-1 paragraph in `docs/ops/multi-agent.md`, and short runs never reached it.

A duty buried at the end of a long rule gets skipped. Name each recurring queue as its own instruction in the loop prompt (`docs/ops/loops/claude-heartbeat.md`), with the exact `gh` query to run. Check a loop's behaviour by reading its run logs, not its prompt.
