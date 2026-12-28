# 2026-12-28: Retire scheduled review heartbeats in favor of direct cross-model review dispatch

## What changed

Retired all scheduled hourly review sweeps and heartbeat loops (removed `docs/ops/loops/claude-heartbeat.md` and all `:05`/`:25`/`:45` staggered schedule / 15-minute check-in timer guidance across `AGENTS.md`, `CLAUDE.md`, `docs/ops/multi-agent.md`, `docs/ops/loops/`, `docs/README.md`, and `.claude/skills/legatum-workflow/SKILL.md`).

Replaced the old "zero cross-vendor calls / wait passively for the next hourly sweep" model with **direct cross-model review dispatch in T3 Code**:
- As soon as a PR diff or Design Review RFC (`needs-design-review` / `design-review:fable`) is ready — alongside CI where possible — the author's session immediately invokes an independent model family via `delegate_task` (`role: "review"`, after checking `orchestrator_capabilities`).
- Strict **two-key independence (`reviewer != author`)**, canonical current-head signed verdicts, `peer-review` + `ci-ok` checks, and the human-only governance fence remain unchanged.
- Review agents do not recursively dispatch reviews; after a new push, the author re-dispatches an independent reviewer to cover the new head SHA.

## Why

With all development sessions running in T3 Code and cross-provider delegation enabled, waiting for hourly scheduled sweeps added needless latency and left agents waiting passively on review loops that the maintainer is turning off. Removing heartbeat instructions from both repository docs and local host configs ensures every model family immediately dispatches independent peer, code, and design reviews upon completion.
