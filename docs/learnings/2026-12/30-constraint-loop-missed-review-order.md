# Why the constraint loop missed "review before the pull request opens"

**Date:** 2026-12-30

The maintainer, not the loop, saw that code should be reviewed before its pull request opens. The loop was only hours old, but its instructions pointed it away from the answer.

**It had the signs.** Its first measurement showed 222 of 360 hours spent revising pull requests, and 491 of 934 CI runs cancelled. It responded by splitting the 222 hours into finer stages, then worked on two single causes: one shared test file and the queue for Macs.

**Why it missed it**
- It ranked waiting time stage by stage, so it only looked for ways to make a step faster. It never asked whether the steps were in the right order.
- Failed reviews had no number of their own. Their cost was spread over several stages, and none of them pointed to the cause.
- It asked for the smallest change to the largest stage, which favours small repairs over changing the process.

**What changed.** The loop now follows real pull requests from request to live site, questions every step and its order, adds up each cause across stages, and counts repeated work.

**Check on past work.** Asking the same questions of the 483 pull requests merged in the 72 hours to about 21:00 UTC on 30 December also found:
- 247 commits had only PASS verdicts, from any reviewer, and were then replaced and reviewed again. In the last 48 hours of that, 54 of 154 were replaced only by merges of `master` that conflicted.
- Replaying the merges of `master` in the last 48 hours of pull requests with `git merge-tree`, 178 conflicted. 42 of those did so in the whole set of recorded game positions at once, because every rules change rewrote them. #4270 had fixed that the same day, without the loop.
- Three pull requests on 30 December had to be reopened as new ones, because the branch-name rule is only checked after opening.
