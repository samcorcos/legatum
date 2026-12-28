## 2026-12-25: 2D pictures match byte for byte only without the graphics chip

- Two sets of 24 pictures from the same build differed in 20 of them, by up to 17 of 255 levels, when the browser drew with the graphics chip on a busy Mac.
- With `--disable-gpu --disable-accelerated-2d-canvas` all 24 were the same byte for byte. Compare the 2D pictures of two builds with those flags, and first compare one build with itself.
- One far view can still catch a town's plate halfway through a fade. Take that picture several times from both builds, and look for the same file in both sets.
