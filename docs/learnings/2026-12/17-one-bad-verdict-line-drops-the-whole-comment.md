# One unparsed verdict line drops the whole review comment

**Date:** 2026-12-17
**Seen on:** #2118 and #2123

`tools/gates/peer_review.py::parse_comment` returns nothing for a review comment if any line in its verdict block is not exactly `<role>: PASS` or `<role>: FAIL`. Two UI pull requests carried `legatum-ui-reviewer: SHIP` (the reviewer agent's prose verdict is "ship", its canonical line is `PASS`). The `peer-review` check then reported all four specialist verdicts as missing, not just the UI one, and both pull requests sat green on `ci-ok` with a peer PASS for an hour.

What to do:

- When `peer-review` lists every specialist as missing on a head that has a full verdict comment, read the verdict lines of that comment before rerunning any review. The cause is usually one malformed line (a word other than `PASS`/`FAIL`, a role listed twice, an unknown role, or no blank line before the findings).
- Repost the block with the canonical line for the same head and say it is a format correction that points at the original review. Editing the old comment also works: an edit counts as a new verdict.
