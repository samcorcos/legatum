# 2026-12-31: a picture copied to a busy graphics chip makes the browser wait

Measured on the first zoom from 1.25x to 4.8x in the real page, for the finer unit models (#4543).

- **On an Intel UHD 770 under Linux** the copy of a finer model's paint sheet (2048x1024, `copyExternalImageToTexture`) made one submit wait about 100 ms in most runs, with only 6 ms of processor time. The close view already took 50 ms a picture there, so the copy probably waits for a chip that is behind; that part is not proven.
- **Splitting it did not help.** Sixteen strips in one picture waited as long, and one strip a picture gave several waits of 30 to 48 ms. Sending the mesh in pieces of 512 KB over several pictures changed nothing measurable. Both were taken out again.
- **On a Mac (M3 Max) there was no wait at all:** the longest time between two pictures was 20.2 ms, with or without a finer model. Measure on the Mac before building anything against a wait seen only on Linux.
- **The larger waits there, 140 to 270 ms twice after a zoom, were the canvas of the flat marks** (`tablePage.ts`), which Chromium on Linux reads back through memory. The Mac did not.
