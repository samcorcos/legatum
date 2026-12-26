## 2026-12-25: Time a small change on the largest map, late in the game

On a smaller board, work that goes over the whole map looks harmless. Four such costs, all found by profile and now gone:

- One new farm asked every work on the map which way to face: 16 ms, now 1.5. The answer depends only on its own hex, so the board keeps it (`Board::turns`).
- Every frame asked of each plant on the map whether the eye or the sun sees it. Now a hex whose plants neither can see is skipped whole: half of all frames went from 16.7 to 8.3 ms. A skip like this must ask the sun too, because a tree out of sight can throw its shadow into the picture.
- Each packet of a turn levelled the whole ground again. Now a packet only marks the board as unsettled, and `Board::settle` does it once.
- Heights asked about every town and unknown hex at every sample. Now they ask once a square. The short way has to add up exactly as the long way does, `SEA + (z - SEA)` and not `z`, or unknown land decides the last bit of a height.

Compare the lists sent to the graphics card, not only pictures: with a skip made wrong on purpose, 803 of 1,880 lists differed but only 9 of 165 pictures.
