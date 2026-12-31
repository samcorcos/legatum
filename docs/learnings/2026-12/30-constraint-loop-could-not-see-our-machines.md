# Why the constraint loop missed jobs that stayed on a busy machine

**Date:** 2026-12-30

The maintainer, not the loop, asked why engine tests and browser tests were running on his overloaded machine when rented ones were free.

**What held them there**
- An agent started the engine tests with `--local`. They did not need it. One reason our instructions gave for that flag was private files, which plain tests of public code do not have.
- The job router kept back browser tests that named a folder for their screenshots, because it did not know the setting.

**Why nobody saw it**
- The loop's instructions said job routing was the health task's work, and its script only asked GitHub.
- The health task saw it and listed it as a fact. It checked that the router worked, not whether the router's reasons were true.
- The router wrote down every reason, but nothing added them up.

**Check on past work.** Adding up the router's reasons for the 24 hours before the fix finds this problem and others:
- 412 refusals because a limit on rented jobs was reached. We had set that limit too low, and the maintainer had found this one first too.
- 87 for the screenshot folder, and 32 more for a different way of naming one.
- 30 for the address of the test relay, which most of those jobs never read.
- 29 for branches in the middle of a merge.

The count shows how often a job was kept back, not how long it waited, because one waiting job is offered many times. Hours have been recorded since this change.
