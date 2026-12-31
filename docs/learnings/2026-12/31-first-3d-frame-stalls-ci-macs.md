## 2026-12-31: The first 3D frame stalls GitHub's Macs, close to the 5-second limit (#4487)

- **What happens:** on a GitHub Mac, the first frame the 3D map draws takes 1.6 to 4.7 seconds to finish. That was so in 50 of 52 openings timed in one run, including all 16 with only one test running (longest 3.6 seconds). The second frame finishes at most 0.45 seconds after the first. The app and the `holdGpu` test helper both call the graphics card stopped after 5 seconds.
- **What probably adds to it:** another test opening the 3D map at the same time. This is a pattern in the logs, not proof. All three failures `Before switching to god ...: Earlier GPU frames did not finish` ended within 0.5 seconds of the recording test beside them, whose last step opens the map. In 86 passing runs the two never ended within 5 seconds of each other. The other failures of this kind had another 3D test running beside them, but their logs don't show whether it was opening the map.
- **Recording a video is not needed for it.** Two tests that record nothing gave the slowest frame.
- **Changed:** tests take turns to draw their first 3D frame (`app/e2e-hosted/firstFrameTurn.ts`). This only stops tests slowing each other.
- **No failures in the follow-up:** 149 `map-3d` jobs passed and none failed in runs started between the merge of #4654 and about 14:40 UTC that day. Three more were cancelled. Of the 149 that passed, 24 started after #4714 merged.
- **Where the time goes, probably:** the first use of each shader. Using them all early took nearly all of the wait out of the first frame. The explanation fits that but is not proven: these virtual graphics cards seem to finish compiling a shader only when something first draws with it. Preparing shaders in advance (`precompileHeavyShaders`) doesn't help with that. Each opening pays again, because it has a new graphics device.
- **A mistake worth knowing:** timing the first frame pass by pass put nearly all the time on the first pass, which paints the ground, and an earlier version of this entry blamed its two shaders. But a frame sends all its passes in one batch, so the first one may be charged with the wait for every shader in the batch. Using the two ground shaders early removed only about half of the wait.
- **Changed, step 1 (#4654):** the map paints one page with nothing on it as soon as it opens.
- **Changed, step 2:** as the map opens, it also runs a whole frame's passes once into a tiny picture nobody sees (`crates/render/src/board/warm.rs`). When the first pack of models of each kind arrives before the first frame, it does the same with one of its pieces. Once a frame has been drawn, nothing runs early any more, but for the shaders of the finer copies of units and towns: those get ready after the first picture, one a frame, and run once in the same unseen picture (`warm_close`). There is no list of shaders to maintain. Fish, flags, spray and other small things that only some views show are left out.
- **Measured on GitHub Macs:** two runs, each on one machine, with the two versions in turn. Middle value (longest):

  | | No warm-up | Step 1 | Step 1 | Step 2 |
  | --- | --- | --- | --- | --- |
  | Run, openings | first, 8 | first, 8 | second, 20 | second, 20 |
  | Start game to the first finished 3D frame | 5.3 s (7.7) | 4.7 s (5.1) | 5.2 s (7.2) | 4.7 s (5.8) |
  | The first frame's own work on the graphics card | 2.2 s (2.7) | 1.2 s (1.3) | 1.2 s (1.8) | 0.15 s (0.36) |
  | Longest time without a new picture | 2.0 s (2.3) | 1.3 s (1.5) | 1.2 s (1.6) | 1.4 s (2.1) |
  | Starts under 5 seconds | 3 of 8 | 7 of 8 | 6 of 20 | 13 of 20 |

  Compare only within a run: the second machine was slower.
- **What step 2 costs:** the longest wait for a new picture is about 0.2 seconds longer. It now comes before the first 3D picture, while the 2D map is up. The wait of about 0.9 seconds at the first 3D picture is gone.
- **The target is still missed:** 90% of starts should take less than 5 seconds. What is left is no longer the first frame but the time before it, about 4.5 seconds. About 3.5 of those are between the graphics device being ready and the first 3D frame being sent, while the page loads and prepares the land and the models. How that splits further has not been measured.
- **On the Apple M3 Max tested:** the 3D map opened in about 1 second. All 20 starts in each version took less than 5 seconds, with no measurable difference between versions. The files came from the same machine, so download time is excluded. Shaders may have been cached between openings. Work on the 5-second target stopped there. Before optimizing a slow result on GitHub's Macs, measure it on real hardware.
- **Tests now take a turn to open the map too:** the slow work moved from the first frame to the opening, where the turns didn't cover it.
- **To time it:** wrap `GPUQueue.submit` and wait on `onSubmittedWorkDone` for each submission. Test durations alone don't show it.
