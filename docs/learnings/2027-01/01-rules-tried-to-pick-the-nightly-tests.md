# 2027-01-01: no rule we tried picks the browser tests a change will break (#5256)

- **Question:** could a command choose at most 15 browser tests for a change, by the files, test ids, control names and
  visible text it edits, and catch half of what the nightly finds later?
- **Answer: none of the rules we tried.** Since 15 December, 51 breakages could be traced to one merged change. The best
  rule would have picked a test that broke for 20 of them (39%). Matching word pairs instead of whole strings caught 18,
  and 24 with 30 tests; the other rules were not tried with 30. The causes were partly found by searching for the same
  text, so the real share is probably lower.
- **How it was counted:** a test that runs at two window sizes counts once. For three breakages found between runs, any
  test in the affected file counted as caught, which also favours the rules.
- **Why:** the best rule works for reworded text (12 of 18) and about half of layout changes (5 of 9). It caught 1 of 12
  where a screen opens, closes or moves at another moment, and 2 of 12 where a rule, default, AI choice or picture
  changed. Those changes often share no text or control name with the test.
- **Any match is no rule either:** most of these changes share some text or control name with more than 100 tests, so
  only the order could help. That order is what was measured.
- **What should help is a shorter gap between full runs.** The same matching, turned round, ranks the changes merged
  since the last run as suspects for a test that now fails. This is an estimate on past changes, as if runs had been
  evenly spaced. With 24 hours between runs (median 93 code changes) the right change is among the first three in 23 of
  48 cases; with four hours (25 changes) in 33; with two hours (10 changes) in 34. Taking the three newest changes
  instead finds 2, 11 and 22. In 13 of the 48 the change and the test share no text, so matching can't find it.
- **This ranking is now a command,** `tools/ci/why_red.py`, and the full run starts every four hours. On the red run of
  1 January it named the right change for all four broken tests; one had no words in common and took the suspects of the
  test beside it.
- **Check an assumed cause against the time of the run.** One change blamed for a failure had merged after that run.

The table of causes is on issue 5256.
