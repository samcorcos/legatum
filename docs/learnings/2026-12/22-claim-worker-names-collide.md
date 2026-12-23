# Two heartbeat runs picked the same worker name

2026-12-22. Two Claude heartbeat runs started in the same minute, both named themselves `claude-hb0005` after the clock, and claimed the same item on #2454 ten seconds apart. The recheck printed both claims, but they looked like one claim shown twice, so the later run carried on and wrote work it then had to drop (#2657).

- End a worker name with random hex (`claude-<4 hex>`, the first form in `docs/ops/multi-agent.md`), never the time alone.
- In the recheck, compare comment ids, not worker names: any active claim (not released, not stale) older than yours wins.
