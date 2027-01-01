# 2027-01-01: no cheap rule picks the browser tests a change will break (#5256)

- **Question:** could a command choose at most 15 browser tests for a change, by the files, test ids, control names and
  visible text it edits, and catch half of what the nightly finds later?
- **Answer: no.** Since 15 December, 51 breakages could be traced to one merged change. The best rule would have picked a
  test that broke for 20 of them (39%). Word pairs instead of whole strings caught 18. With 30 tests, the best was 24.
  The causes were partly found by searching for the same text, so the real share is probably lower.
- **Why:** the rule works for reworded text (12 of 18) and about half of layout changes (5 of 9). It fails when a screen
  opens, closes or moves at another moment (1 of 12) and when a rule, default or AI choice changes (2 of 12, with art).
  Nothing in those changes names what the test uses.
- **Any match is no rule either:** most of these changes share some text or control name with more than 100 tests, so
  only the order could help. That order is what was measured. A test that runs at two window sizes counts once.
- **What does help is a shorter gap between full runs.** The same matching, turned round, ranks the changes merged since
  the last run as suspects for a test that now fails. With a day between runs (median 73 code changes) the right change
  is among the first three in 25 of 48 cases. With four hours (18 changes) it is 40, with two hours (10) it is 43.
- **Check an assumed cause against the time of the run.** One change blamed for a failure had merged after that run.

The table of causes is on issue 5256.
