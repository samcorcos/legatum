# 2026-12-30: CI speed changes merge after independent review

- **Question put to the user:** "Can it merge CI workflow changes after independent review? Today those need you, so many CI fixes would still land on your desk. I'd allow speed and scheduling changes, but keep permissions, secrets, deploys and removing checks with you."
- **Decision (user, 2026-12-30):** "Yes".
- **The rule:** [CI speed changes](../../../ops/multi-agent.md#ci-speed-changes) lists what qualifies. Everything else in `.github/workflows/` still waits for the maintainer, apart from the existing exception for Dependabot version pins.
