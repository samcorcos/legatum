# Six-player random all-civilizations AI benchmarks only (2026-12-29)

**Decision:** All AI benchmarks going forward run only six-player games with all six seats drawn uniformly at random without replacement from the full civilization roster (`players=6`, `random_all_factions=true` on `.github/workflows/ai-bench.yml`, or `--players 6 --random-all-factions` locally).

- Applies to every AI benchmark: screening, held-out confirmation, regression checks, single-faction studies, search/policy comparisons, and whole-table censuses.
- Do not run 8-player (or other player-count) AI benchmark confirmations or require them for acceptance. Improvement in 8-player games is welcome if it translates, not a test gate.
- Leave `all_factions`, `factions`, `rotate_factions`, and `include_faction` unset. Never pin, force, fix, exclude, or reroll seeds for a specific civilization; analyze any target civilization from its observed seat appearances and statistical uncertainty within the full six-player random sample.
- Keep paired execution on identical seeds and lineups, verify `players=6` and `--random-all-factions` provenance from artifacts, and preserve human replay gates (`tools/sim/human_bench.py`), deterministic unit/pin tests, playable game modes, historical benchmark records, and existing statistical/merge gates.

**Why:** The maintainer directly set a single standard benchmark format for all future AI tests: "don't do the 8 player benchmark. only run tests on the 6 player game. if that translates to the 8 player game, then that's nice, but we only need to benchmark against all random civs in the 6 player game. please set that for all tests going forward."

**Supersedes:** Earlier active documentation recommending 8-player `--all-factions` confirmations, `--include-faction` pinned single-faction screens/held-outs, fixed `--factions` + `--rotate-factions` benchmark rosters, 8-player `tools/sim/ablate.sh` ablation runs, and 1v1 / 3-player AI benchmark staging in `.claude/skills/legatum-ai-bench/SKILL.md`, `docs/ops/loops/normal-ai-ratchet.md`, `docs/status/faction-ratchet-ledger.md`, `.claude/skills/legatum-design/references/how-to-propose.md` (1v1/3-player AI measurement and 1v1 proxy-metric rulings; the human-play gate in `tools/sim/human_bench.py` remains preserved), `.claude/skills/legatum-factions/`, `.claude/skills/legatum-rules/references/experiments.md`, `.claude/skills/legatum-workflow/`, and `.claude/skills/legatum-ops/SKILL.md`.

Issue/PR: #3919.
