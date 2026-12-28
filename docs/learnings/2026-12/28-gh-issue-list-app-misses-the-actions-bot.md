# `gh issue list --app github-actions` finds nothing

28 December 2026, #3749. To find the issues a workflow opened with its own token, `gh issue list --app github-actions`
returns an empty list without an error, even in a repository full of them. A workflow that uses it to avoid duplicates
opens a new issue every run. Use `gh api -X GET 'repos/{owner}/{repo}/issues' -f creator='github-actions[bot]'`, as
`tools/ops/ask-check.sh` does, with a marker in the body to tell one workflow's issues from another's. A fake `gh` in a
test can't show this: try the filter on a public repository that has such issues.
