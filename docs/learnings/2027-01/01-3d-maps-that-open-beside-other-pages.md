## 2027-01-01: Another page can hang the graphics card of a GitHub Mac while a 3D map opens (#4925)

- **What happened:** a `map-3d` test now and then fails with `The graphics device was lost ... Caused GPU Timeout Error` (once `Caused GPU Hang Error`). From 04:10 to about 17:30 UTC on 1 January, 6 of about 330 jobs without a fix did. One more did on the first version of this fix.
- **Shown on GitHub Macs, closing:** a page that closed while another opened its map lost the card in 14 of 93 rounds. Closing in turn: 0 of 92. Why closing does this is not known.
- **Shown on GitHub Macs, a gap in the turns:** the tests took one turn to open a map and another for its first picture, and another page could open its map in between. One loss was caught with timings (1 of 68 rounds with a late map): a map gave up its first turn and sent the work for its models, and 0.04 seconds later the next page began to open. That page's first work kept the card busy for about 5 seconds, and the first page's work waited 10 seconds until the Mac ended it.
- **Tried in #5174, did not work in CI, undone:** one turn from opening a map until its first picture was done, and a turn to close a page (test code only). The limit was 4 lost cards in 480 jobs, and 6 were lost in the first 31.

  | Code tested (jobs from 14:30 to 20:25 UTC on 1 January, by the `master` commit each really tested) | `map-3d` jobs | Lost the card |
  | --- | --- | --- |
  | Without #5202 and #5174 | 79 | 4 (5%) |
  | With #5202 only | 41 | 3 (7%) |
  | With both | 31 | 6 (19%) |

  The small numbers, different periods and other merges leave open whether it made things worse. So the two effects measured here are real in those repeated rounds, but preventing them did not stop the failures in CI, and the cause of those is not known.
- **Losses with #5174 in place:** 4 of the 6 jobs lost it in "an active 3D map retires before paint on rejected upload and retries the current view", and 2 in "an empire that falls goes on to watch, seat by seat". In the two looked at closely, the card was lost 6.7 and 6.8 seconds after the map got its turn to open again. No page was closing and no other map was opening.
- **Measured for the gap:** two GitHub Macs, two pages opening a late map over and over, 46 rounds each way. The longest time a batch of work took was 8.2 seconds with two turns and 5.3 with one. Rounds with a batch over 5 seconds: 10 and 2. Neither way lost the card, so this shows shorter waits, not fewer failures. The middle round of four openings took about 5 seconds longer (34.6 against 29.8).
- **How the seven CI failures fit** (times worked out from the logs, so about half a second off):
  - Ended 10:43, 12:01 and 14:19: the page beside finished its last check within 0.4 seconds of the failing test starting to wait for its map, and closed. The card was lost 7 to 9 seconds later.
  - Ended 17:12, the one that said "Hang": the page beside closed about 4 seconds after the wait began, and the card was lost about 2 seconds later.
  - Ended 14:37 and 16:58, and the one on the first version: no test beside it finished between the start of the wait and the loss. Another test that opens maps ran beside each. The log does not say when, so the gap is likely but not proven.
  - An earlier failure, ended 02:17, gave no reason. Its map gave up at about the moment the page beside it began to close. The times are too close to tell which came first, so nothing clearly points to closing.
- **Tried without a loss:** beside a small map that opened, a page that opened its own map (116 rounds), freed its map (57), loaded a document (58), drew without pause (58) or did nothing (57). A trigger rarer than about 1 in 20 could be missed. Painting a late map as before #5112 or as after it: 0 of 67 rounds and 1 of 68, which tells nothing.
- **Not shown:** whether any of this can happen on a real graphics card.
- **How to measure it:** wrap `GPUQueue.submit` and time `onSubmittedWorkDone`. The longest batch of a round shows a difference long before lost cards do.
- **Reading these logs:** the test printed the reason only when its 45-second wait ran out, so the time of that line was not the time of the loss. I took it for that once and wrongly "corrected" a right reading. The reason now carries its own time (the one part of #5174 that was kept).
- **Before believing a test fix like this:** repeated rounds on a GitHub Mac show whether one trigger is gone, not whether it is the one CI hits. Count CI jobs by the `master` commit each really tested, and set a limit that shows failure within 30 to 60 jobs.
