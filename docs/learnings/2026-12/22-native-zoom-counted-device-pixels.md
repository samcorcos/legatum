# A native map limit must count points, not device pixels (2026-12-22)

The native camera's zoom is device pixels per world pixel, but its limits were fixed numbers (0.15 and 3.0). The same
limit was 1.5 points at 2x and 1.0 at 3x, so once games opened at 0.9 points a 3x phone could zoom in by only 11%.
Multiply any limit, threshold or width on the native map by the screen's density, and test it at 1x, 2x and 3x
(`ZoomLimits` in `crates/render/src/camera.rs`).

The web never draws above 2x density, so its closest zoom (2.4) lands exactly on the finest land level (4.8). A 3x
phone at 2.4 asks for 7.2 and stretches that level by half.
