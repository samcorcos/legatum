## 2027-01-01: The graphics chip idles while the browser waits to show the last picture

This explains the last point of `01-3d-painting-ground-before-it-shows.md` (issue 3820). A browser trace on High, Intel UHD 770, headless Chromium on Linux. It lasts 11.6 s: a
pan of 3 s to warm up, the 8 s that are timed, and the moments round them.

- Of 308 pictures shown, 33 kept the browser's graphics thread in `SkiaOutputSurfaceImplOnGpu::SwapBuffers` for more than 50 ms, and the longest for 151 ms. That one used
  the processor for 2 ms, so the thread was waiting, not working. It spent 6.7 of 11.6 s in that step in all.
- The page's own graphics commands run on that same thread, so they wait too. In each of the seven gaps of more than 150 ms the thread spent 105 to 151 ms there and 4 to 20 ms on the
  page's commands.
- **What the thread waits for is not proven.** The trace shows where the time goes, not why, so the map's own drawing may still play a part. A headless browser has no screen,
  so this step may also differ on a real one. Compare the chip's own time for a picture, which this does not touch, and do not read the pictures a second from a headless run
  as what a player gets.
