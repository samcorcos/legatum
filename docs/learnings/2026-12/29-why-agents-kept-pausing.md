## 2026-12-29: Why agents kept pausing for the maintainer

- **Merges were refused.** `peer-review` became a required check at 00:55 UTC, and GitHub did not count results published into an older check suite (#3880). About 14 PRs with green checks waited. Each reviewer noted the refusal on its own PR and stopped; the fix (#3881) is the maintainer's to merge, and nobody told them directly.
- **An author invented a hold.** #3674 stayed a draft until the maintainer had "seen the pictures", with a "do not merge" line in every review brief. No rule asked for it, and `peer-review` cannot pass on a draft.
- **Side questions were asked as if they blocked the merge.** Both were follow-ups that could be undone, and the agent already had a recommendation.
- What changed: `legatum-workflow` now says to act on a recommendation that can be undone, never to hold a finished PR for an OK, and to raise a shared merge blocker with the maintainer at once.
