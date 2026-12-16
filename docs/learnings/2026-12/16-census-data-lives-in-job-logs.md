# Census results survive in Actions job logs, not artifacts (2026-12-16)

- `ai-bench.yml` artifacts (`ai-bench-summary`, shards) expire after 7 to 14 days. In cloud sessions their download host (the Actions results blob store) is blocked by the network proxy anyway.
- The "Summarize paired results" job log prints the run's settings (`BASE_SHA`, `CAND_SHA`, `SEED_START`, ...), the paired-games line and the full per-faction table. `gh api repos/samcorcos/legatum/actions/jobs/<job id>/logs` reads it from anywhere for 90 days (strip the timestamp at the start of each line). Logs back to 2026-12-08 still held their tables.
- So post a census's table on its PR or issue (where results now live, per the ai-bench skill) from the job log, and do it soon after the run.
