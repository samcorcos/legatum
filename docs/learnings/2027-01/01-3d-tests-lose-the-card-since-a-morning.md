## 2027-01-01: GitHub's Macs began to lose the graphics card in the 3D map tests on one morning (#4925)

The cause is still not known. This is what was measured after #5174 failed and was undone.

- **When it began:** of the 400 `map-3d` jobs that ran their tests from 04:10 to 20:25 UTC on 1 January, 16 lost the card. All 16 tested code with #5075 (scanned rock on high ranges), out of 239 such jobs. The 161 jobs without it lost none. The first loss was on the pull request of #5075 itself.
- **#5075 alone does not explain it:** two tests that often lost the card were repeated in turn on two GitHub Macs, each time with the code of one commit. The table has the middle value of the longest batch of graphics work in a round (5 or 6 rounds each).

  | Code | Mac 1 | Mac 2 |
  | --- | --- | --- |
  | Just before #5075 | 3.8 s | 4.3 s |
  | #5075 | 4.8 s (+24%) | 4.9 s (+12%) |
  | That evening, after the undo | 6.7 s (+75%) | 7.9 s (+82%) |
  | The same, with one test at a time | 3.7 s | 4.0 s |

  The limit set beforehand was 25% on both Macs. #5075 missed it, and all the changes of that day together passed it. Which of them matter was not measured.
- **Lost cards in those rounds:** 1 of 11 just before #5075, 1 of 10 with it, 1 of 10 in the evening, 0 of 10 with one test at a time. Too few to compare. The older code can lose the card too.
- **One test at a time is not a cure:** in a run of CI's own list with one worker, a map that opened again had its first work stuck for 10.6 seconds with no other test running, and the browser lost its graphics.
- **What one worker costs,** one run each: the three shards took 374, 227 and 146 seconds with two workers. With one, the last two took 255 and 185. The first took 764, but about 4 minutes of that was the failed test.
- **Losses continued after the undo of #5174:** 4 of the first 25 jobs with it lost the card.
- **Count a second message too:** when the browser's whole graphics process goes, the log says `No suitable graphics adapter found` or `[Device] is lost`, not `The graphics device was lost (Unknown)`. `(Destroyed)` is normal: some tests do that on purpose.
- **Look for the start before the cause.** Sorting all jobs by the `master` commit they tested took a few minutes, and showed that the failures had a beginning. Two fixes to how tests take turns had been built before anyone looked.
- **`gh api` refuses to print logs with colour codes** and gives an empty file. Add `--allow-escape-sequences`.
- **Sort file names with `LC_ALL=C` on both systems** before `comm` compares lists from Linux and a Mac. Otherwise it reports files as missing that are there.
