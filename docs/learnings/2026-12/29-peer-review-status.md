## 2026-12-29: Publish peer review as a commit status

- GitHub can attach a check run created with the Actions token to an older workflow suite. A green check there can leave a required context waiting.
- [Five blocked heads and a clean comparison](https://github.com/samcorcos/legatum/issues/3880#issuecomment-8170000018) matched this pattern. The ruleset did not identify the failing requirement directly.
- Publish pending and final statuses on the exact commit. Read the newest matching context, since a newer pending or failed evaluation supersedes an earlier pass. Follow the [rollout checks](../../ops/multi-agent.md#required-peer-review-check) before relying on live enforcement.
