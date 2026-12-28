# Maintainer operations

Moved from `CLAUDE.md` (2026-11-22), so agents that do game work don't load it every session. It records model routing and maintainer-side operations. Multi-agent GitHub coordination lives in `docs/ops/multi-agent.md`; the operations playbook is the `legatum-ops` skill.

## Model routing

- Pick the cheapest model that meets the quality bar for every task (table in the `legatum-workflow` skill).
- Sonnet 5.5 (half Opus's price) is the default for Claude agent implementation work; Opus 5.5 for design judgement, novel architecture and hard debugging.
- Fable is allowed for diagnosis, design reviews (`design-review:fable`), and audit agents (user, 2026-11-11). The performance supervisor runs on Fable (user, 2026-11-22).
- Codex/ChatGPT, Claude, and Gemini coordinate on GitHub PRs under the two-key peer-review and peer-merge model, dispatching an independent model family directly in T3 Code for peer, code, and design reviews (`docs/ops/multi-agent.md`).

## Retired Mac-era Codex/Astra queue (retired 2026-12-25, #3161)

The former Mac-hosted Codex/Astra queue runner and reviewer loops (`runner.sh queue`/`reaper`/`reviewer` under the deleted Astra tools directory) were retired on 2026-12-25 (`docs/design/decisions/2026-12/26-retire-aws-mac-tooling.md`). All agent implementation and peer review now happen via GitHub Issues and PRs (`docs/ops/multi-agent.md`).
