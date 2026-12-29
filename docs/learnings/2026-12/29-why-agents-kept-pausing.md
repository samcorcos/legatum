## 2026-12-29: Why agents kept pausing for the maintainer

- **Merges were refused, and the maintainer was not told.** `peer-review` became a required check at 00:55 UTC, and GitHub did not count results published into an older check suite (#3880). Agents found the cause and wrote the fix (#3881), which passed review at 01:13 UTC. Only the maintainer may merge it. It had no assignee and no mention of them, so approved PRs waited on a click nobody had asked for.
- **An author invented a hold.** #3674 was kept as a draft pending the maintainer's look at its pictures. No rule asked for that, and `peer-review` cannot pass on a draft.
- **Side questions were asked as if they blocked the merge.** Both were follow-ups that could be undone, and the agent already had a recommendation.
- What changed: `legatum-workflow` now says to act on a recommendation that can be undone, never to hold a finished PR for an OK, and to raise a shared merge blocker with the maintainer at once.
