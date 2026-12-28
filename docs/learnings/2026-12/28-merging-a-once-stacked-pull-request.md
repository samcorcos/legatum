## 2026-12-28: A pull request that was once stacked merges only through GitHub's background merge

- GitHub remembers a stack. #3536 was opened on top of #3512. After #3512 merged and #3536 sat on `master`, `gh pr merge` still refused it, with `--auto`
  and without: "This pull request is part of a stack and must be merged using the asynchronous merge REST API".
- What works, by the second key as always:
  `gh api -X PUT repos/<owner>/<repo>/pulls/<N>/merge-async -f sha=<reviewed head> -f merge_method=squash -f merge_action=direct_merge`,
  then `gh api repos/<owner>/<repo>/pulls/<N>/merge-async/<uuid>` until it says `merged`. Leave `bypass_rules` out.
- It merges every open pull request below that one in the stack too. Look first: `gh api repos/<owner>/<repo>/pulls/<N> --jq .stack`.
  There is no `--auto`, so it needs someone there once `ci-ok` is green.
- For a small follow-up, branch from `master` and wait for the first to land, unless it cannot stand without it.
- A rerun of a failed check tests the pull request on the same old `master` as before. When the cure is on `master` (#3580, a rounding fault that failed
  random runs), close and reopen the pull request: same head, same verdicts, a new test merge. This drops auto-merge, so the second key arms it again.
