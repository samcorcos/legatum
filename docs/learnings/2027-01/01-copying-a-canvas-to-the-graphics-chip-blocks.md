## 2027-01-01: Copying a large canvas to the graphics chip stops the page for 0.1 to 0.2 s

Found while removing the one slow frame from the zoom to the Empire map (`claude/empire-zoom-transition`, `?empirezoom=1`, off by default).
Today's 3D map has the same pause each time the zoom passes another 1.25 times.

- **The cause.** The borders and marks are painted on a 2D canvas and copied with `copyExternalImageToTexture`. Chrome keeps that canvas on the
  graphics chip, so the copy waits for the frames under way, then for the canvas to be drawn, then for it to be read back. On the Intel UHD 770 a page
  of 2500 x 1470 px took 105 to 154 ms. A script profile shows nothing: only a Chrome trace with the `gpu` categories does (`ReadbackImagePixels`).
- **The cure.** Paint it in parts of 448 px on a canvas made with `willReadFrequently: true`, which stays off the chip, one part a frame, before it is
  needed. Keep two finished pages, one for the view and one for the whole change, and switch between them (`app/src/map/tablePage.ts`).
- **An icon that had just loaded made every page out of date.** The page listed `iconEpoch()` among the things it depends on, but shows no icon. The
  first zoom loads new icons, so the page painted ahead was thrown away just when it was needed. Log which dependency changed before blaming the timing.
- **Sizes that change on every frame must not be keys of a picture cache.** Unit flags shrank smoothly, so each frame made new canvases, about five a
  frame, and pushed the city signs out of the cache too. Rounding the size to half a pixel brought that to 0.2. On the Mac each stall over 50 ms was a
  garbage collection.
- **Destroy a WebGPU texture when it is replaced.** In a browser, dropping it in Rust only lets go of it. The memory stays until a garbage collection.
- **Put a time limit on every timing run that holds the shared graphics slot.** One of mine hung and kept other work waiting for 27 minutes.
