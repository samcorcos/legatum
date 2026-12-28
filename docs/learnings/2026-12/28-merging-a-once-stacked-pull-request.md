## 2026-12-28: A pull request that GitHub still counts as stacked merges only through its background merge

- #3536 was opened on top of #3525. After #3525 merged and #3536 sat on `master`, GitHub still listed both in one stack and refused `gh pr merge`, with
  `--auto` and without: "This pull request is part of a stack and must be merged using the asynchronous merge REST API". See it with
  `gh api repos/<owner>/<repo>/pulls/<N> --jq .stack`. #3577 stood on #3536, was moved to `master` before that merged, had no stack any more, and merged as usual.
- The background merge takes every open pull request below that one along, and the head it is given pins only the top one. So first look at each below it.
  If one is still open, stop: it is reviewed and merged by itself first, in order, under the usual rules (two keys, human-only paths, exact head).
- With none open below, and `ci-ok` and `peer-review` both green on the reviewed head, the second key merges it. This repository has no merge queue:
  `gh api -X PUT repos/<owner>/<repo>/pulls/<N>/merge-async -f sha=<reviewed head> -f merge_method=squash -f merge_action=direct_merge`.
  Leave `bypass_rules` out. Where there is a merge queue, use the queue instead.
- Then ask `gh api repos/<owner>/<repo>/pulls/<N>/merge-async/<uuid>` while it says `pending`. `merged` is done. On `failed`, stop and read its message.
  `enqueued` is the last word for that request and not a merge: from there on look at the pull request itself.
- For a small follow-up, branch from `master` and wait for the first to land, unless it cannot stand without it.
- A rerun of a failed check tests the pull request on the same old `master` as before. When the cure is on `master` (#3580, a rounding fault that failed
  random runs), close and reopen the pull request: same head, same verdicts, a new test merge. This drops auto-merge, so the second key arms it again.
