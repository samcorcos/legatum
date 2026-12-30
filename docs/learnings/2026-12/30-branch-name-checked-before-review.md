## 2026-12-30: A wrong branch name is caught before review, and the rule stays

From #4400. Three pull requests (#4341, #4343, #4388) were opened from `t3/` branches, refused by `peer-review`, and opened again.

- **What the name protects.** A pull request's branch cannot be changed after it opens; its labels can. If `claude/x` is relabelled `author:chatgpt`, the check sees the conflict and refuses, so Claude cannot pass its own work.
- **Why commit trailers do not replace it.** In the last 100 pull requests, 21 agent ones had commits with no family trailer. Trailers can also be rewritten along with the labels.
- **What changed.** `tools/gates/check.py HEAD`, which authors already run before review, now fails on the checked-out branch when its name does not start with an agent family.
