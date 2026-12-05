## 2026-12-04: A squash merge leaves the measured commit out of master

- A replay that checks out a measured SHA needs that object locally. The multifront report from PR #652 landed by squash, so a master-only checkout lacked the measured Rules 75 commit.
- The original commit is an ancestor of the published `refs/pull/652/head`. Fetch that ref before the replay and retain the checks for the exact commit and rules version.
