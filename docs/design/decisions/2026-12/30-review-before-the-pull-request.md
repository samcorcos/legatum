# Code is reviewed before its pull request opens

**Date:** 2026-12-30

**Decision (maintainer):** "maybe we [can] have the session themselves trigger one of [the] other model families to do the code review and iterate until it passes". He expected this to shorten the back and forth, cut wasted CI, and leave fewer pull requests stuck in `peer-review` that sessions forget.

**What we do:** the author's session has another model family review the local commit and fixes what it finds until it passes. Only then does it open the pull request, from that same commit. The reviewer posts its verdict there. He expected one more review round on GitHub; it is not needed, because a verdict belongs to a commit and the commit has not changed.

**Why:** in the 24 hours to 20:45 UTC on 30 December, 76 of 139 merged pull requests failed the first version reviewed. Those took a median of 1.9 hours from opening to merge, and the rest took 0.8. Of the 969 CI runs in the same period, 515 were cancelled, nearly always by a newer push.

**What changes with it:** a claim is now the marker on the issue, not a Draft PR, because every push to a Draft PR starts a full CI run. The claim names the branch and the files it expects to change.

**Not changed:** who may review, the specialist roles, `ci-ok`, exact-commit verdicts and human-only paths.
