# Six-player random all-civilizations Proxy gate (2026-12-29)

**Decision:** New simulated Proxy runs in `tools/sim/human_bench.py` use only six-player games drawn uniformly at random without replacement from the full civilization roster (`--players 6 --random-all-factions`), rotating only the Proxy's seat modulo 6 without replacing or rearranging the drawn six-civilization lineup.

- `legatum-sim` permits `--proxy` under exactly two protocols and refuses everything between:
  1. Six players **with** `--random-all-factions` (new gate protocol, starting Proxy seat `0..5`).
  2. Eight players **without** `--random-all-factions` (legacy path retained only for historical compatibility and deterministic tests; no new eight-seat benchmark runs or gating).
- Preserves Proxy v7, Peace start, barbarians off, Hard opponents, 16 paired games on seeds `1–16`, and the existing relative pass rule (candidate panic or exact two-sided McNemar `p < 0.05` Hard-stop regression).
- Records `player_count`, `random_all_factions` (read from `meta.command`, defaulting to off when absent), and `roster_type` in `human_bench.py` protocol checks, `summary.json`, and Markdown reports, prints a `## Coverage` summary (parts run/compared, counts, active `--split`/`--category`/`--ids`/`--smoke` filters, and Proxy protocol) directly above the gate verdict, and rejects mixed paired/unpaired parts or orphan candidate flags in `human_bench.py report`.
- Preserves recorded human games (`tools/sim/fixtures/human-games/`), curated checkpoints (`tools/sim/fixtures/human-checkpoints.json`), historical report reading, and mixed-protocol / crossed-lineup / crossed-seed refusal.
- Never compare six-seat random-roster Proxy rates against the historical eight-seat 16/16 baseline. After merge, run a same-build A/A check and record the first six-seat baseline on `master` (including #3891, missions standard, which has already merged); re-record if #3930 (Industry standard, pending in draft #3952) or another simulator-default change lands afterward, and return to design review if Hard stops fewer than 6 of 16.

**Why:** The simulated Proxy part of `human_bench.py` creates new simulated games, so keeping it on eight players conflicted with the six-player random all-civilizations benchmark rule (#3919), while deleting it would drop a merge gate. Drawing six random peoples from the full roster also broadens faction coverage compared with the old 16-game schedule (which excluded Egypt, Rome, Russia, and Inca).

**Supersedes:** Earlier documentation describing `tools/sim/human_bench.py`'s Proxy as untouched eight-player runs in `.claude/skills/legatum-ai-bench/SKILL.md`, `.claude/skills/legatum-design/SKILL.md`, `.claude/skills/legatum-design/references/how-to-propose.md`, and `docs/sim-results/human-bench/README.md`.

Issue/PR: #3943 / #3949.
