# The full browser tests run on master every four hours (2027-01-01)

**Decision (#5256).** `e2e-nightly.yml` starts every four hours from 01:17 UTC instead of once a day at 09:17. Every four hours the constraint loop reads the newest finished run with `tools/ci/why_red.py`, opens an issue for each failure that names the merges to suspect, and has it repaired the same day. A failure from a run it missed still shows as already red, unless it has gone since.

**Why:** one of the last 15 scheduled runs passed. Faults pile up over a day, and no rule we tried could pick the tests a change will break beforehand. With a day between runs a failure has about 93 code changes to suspect; with four hours, about 25. On past breakages the right one would be among the first three suspects in 33 of 48 cases instead of 23.

**Why not more often:** every two hours finds 34 of 48, one more, for twice the machines. A run also takes up to about two hours, and a new one cancels one still in progress. Four hours leaves room.

**What it costs:** nothing for pull requests that we could measure. Over three days, jobs on the Linux machines waited 0.8 minutes on average while a full run was going, and 1.0 while none was. The run uses no Macs. Of the four possible starting hours, this one had the shortest waits (0.5 minutes on average against 0.6 to 1.4).

**Check:** of the first 20 scheduled runs at least 14 are green, and every new failure has a named suspect within one run.
