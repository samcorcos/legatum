# Documentation

| Read | For |
| --- | --- |
| [../.claude/skills/legatum-rules/references/index.md](../.claude/skills/legatum-rules/references/index.md) | How the game works, verified against the code: orders, turn resolution, what is available when, and the systems that do not exist. Start here before proposing a mechanic. |
| [../ARCHITECTURE.md](../ARCHITECTURE.md) | Crate graph, turn pipeline, determinism, clients, saves, AI layers. |
| [engineering-notes.md](engineering-notes.md) | Dated engine, determinism, AI measurement, testing, and UI boundary lessons from development. |
| [game-archive.md](game-archive.md) | The game-recording format used for analysis. |
| [../.claude/skills/legatum-ai-bench/SKILL.md](../.claude/skills/legatum-ai-bench/SKILL.md), [sim-results/human-bench/README.md](sim-results/human-bench/README.md), [status/faction-ratchet-ledger.md](status/faction-ratchet-ledger.md) | How the AI is measured and improved today (hosted 6-player random-roster benchmarks, the human-play merge gate for AI changes, and the faction ratchet census ledger). Historical September/October 2026 AI studies: [ai-competitiveness.md](ai-competitiveness.md), [strategy-diversity.md](strategy-diversity.md), [ai-evolution.md](archive/ai-evolution.md), [ai-proxy-benchmark.md](archive/ai-proxy-benchmark.md), [human-playbook-benchmark.md](archive/human-playbook-benchmark.md), [opening-league.md](archive/opening-league.md). |
| [neural-tactical-ai.md](neural-tactical-ai.md) | Experimental offline GPU guide: training quantized neural evaluators (`#1103`, Draft PR `#1120`) and Entity-Attention tactical combat policies (`#1122`) for future integer Rust/WASM integration (not yet shipped in the browser AI). |
| [sim-results/](sim-results/) | Methodology and reproducible results for the simulation benchmarks. |
| [design/design-doc.md](design/design-doc.md) | Vision, pillars, central index of all Principles charters, cut list, and core game design. |
| [design/advisor-discovery.md](design/advisor-discovery.md) | When useful controls are taught, and how gameplay reviews check feature discovery. |
| [design/](design/) | Design notes and art-direction records, with prompts. |
| [research/](research/) | Background research on 4X design. |
| [sound-qa.md](sound-qa.md), [celebration-sound-qa.md](celebration-sound-qa.md) | Measured audio levels of the shipped sounds. |
| [ops/multi-agent.md](ops/multi-agent.md) | How Claude, ChatGPT/Codex, and Gemini coordinate on this repo via GitHub Issues, Draft PR locks, two-key cross-model peer merge, and direct cross-model review dispatch in T3 Code. |
| [ops/loops/](ops/loops/README.md) | The seven improvement loops (human gameplay & playtesting, AI strength & faction balance, diplomacy, game rules, 3D art & map readability, performance, and oldest-first UI audit), their parallelization rules, the "what loops can I run right now?" discovery protocol, and separate operational jobs. Scheduled review/heartbeat loops are retired; what is actually running lives in each scheduler. |

Build and contribution instructions are in [../CONTRIBUTING.md](../CONTRIBUTING.md).

The development layer is public too: `CLAUDE.md`, `AGENTS.md`, `GEMINI.md` and `.claude/` (skills, agents, hooks) record how the project is run with AI agents; `docs/learnings.md` is a short digest of the engineering log, whose full archive is `docs/learnings/` (one file per entry; the older month files are closed) (`engineering-notes.md` is the curated version); `docs/ops/`, `docs/status/` and `tools/` hold the operations side (multi-agent coordination, cloud build box, spot simulations, test gates).
