## 2026-12-31: The first 3D frame stalls GitHub's Macs, close to the 5-second limit (#4487)

- **What happens:** on a GitHub Mac, the first frame the 3D map draws takes 1.6 to 4.7 seconds to finish. That was so in 50 of 52 openings timed in one run, including all 16 with only one test running (longest 3.6 seconds). The second frame finishes at most 0.45 seconds after the first. The app and the `holdGpu` test helper both call the graphics card stopped after 5 seconds.
- **What probably adds to it:** another test opening the 3D map at the same time. This is a pattern in the logs, not proof. All three failures `Before switching to god ...: Earlier GPU frames did not finish` ended within 0.5 seconds of the recording test beside them, whose last step opens the map. In 86 passing runs the two never ended within 5 seconds of each other. The other failures of this kind had another 3D test running beside them, but their logs don't show whether it was opening the map.
- **Recording a video is not needed for it.** Two tests that record nothing gave the slowest frame.
- **Changed:** tests take turns to draw their first 3D frame (`app/e2e-hosted/firstFrameTurn.ts`). This only stops tests slowing each other. Whether it ends the failures is not known yet.
- **Where the time goes:** the first use of the two shaders that paint the ground's pages (`paint_page` and `paint_page_and_crops`). In 16 openings timed pass by pass on a GitHub Mac, the first frame took 2.1 to 3.7 seconds (middle value 2.7), nearly all of it there. The next frame finished within 0.16 seconds, even when it painted 32 pages. How the time splits between the two shaders is not clear.
- **Why, probably:** these virtual graphics cards seem to finish compiling a shader only when something first draws with it. That fits the timings but is not proven. Each opening pays again, because it has a new graphics device.
- **Changed after that:** the map paints one page with nothing on it as soon as it opens (`Board::warm`), so the shaders are ready sooner. It runs the real painting code, so a new ground shader is covered without a list to maintain. On an Intel graphics card, over 4 openings each way on a busy server, the middle time from Start game to the first finished 3D frame fell from 3.0 to 2.2 seconds.
- **Measured on one GitHub Mac, 8 openings each way, in turn:**

  | Middle value (longest) | Without | With |
  | --- | --- | --- |
  | Start game to the first finished 3D frame | 5.3 s (7.7) | 4.7 s (5.1) |
  | The first frame's own work on the graphics card | 2.2 s (2.7) | 1.2 s (1.3) |
  | Longest time without a new picture | 2.0 s (2.3) | 1.3 s (1.5) |

  The 7.7 seconds was the first opening of the run. Without it, the middle value without the warm-up is 5.0 seconds, so the gain is 0.3 seconds, not 0.6.
- **The target was missed:** 90% of starts should take less than 5 seconds. With the warm-up 7 of 8 did, against 3 of 8 without, on one virtual Mac.
- **Not solved:** the first frame still takes about 1.2 seconds of work, so the warm-up removes about half of it. What the rest is has not been measured.
- **Tests now take a turn to open the map too:** the slow work moved from the first frame to the opening, where the turns didn't cover it.
- **To time it:** wrap `GPUQueue.submit` and wait on `onSubmittedWorkDone` for each submission. Test durations alone don't show it.
