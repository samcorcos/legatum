Evidence for issue 4845. Never merge. It changes no game code.

- `war_goals_probe.rs`: the test that plays the positions. Copy it to `crates/wasm/tests/`.
- `probe-switches.patch`: test-only switches in the AI: prints why today's campaign planner refuses, can relax two of its rules, and can tell the AI its target city. Apply it with `git apply`.
- `run.log.gz`, `summary.txt`: the output on commit cb38ec1e03, and `summarise.py`, which makes the summary from the log.

Run: `cargo test --release -p legatum-wasm --test war_goals_probe -- --nocapture --test-threads=1`.

Names in the output: `normal` is the Normal AI playing the seat. `front` is today's Campaigns with at most two targets. `fix` repairs two refusal rules, `home` lets units in safe cities join. `namedwar` is one goal with the AI's basic planner. `namedai` is the full planner with other enemy cities hidden. `pinai` tells the full planner its target. `safepinai` also keeps units in threatened cities, and is the proposed design. `nolook` removes look-ahead. `earlier-run.log.gz` has the rows `once` (groups set on the first turn only) and `managed` (every idle unit assigned again each turn).

Written by Claude (Anthropic; agent: claude)
