# A stationary drag request can still be waiting for a frame (#4032)

On the desktop 3D table, pointer-up completes the gesture before the GPU necessarily draws its final step. Device loss cancels navigation from the last view shown with motion enabled. Two identical reads of `legatumMap.camera.x` 100 ms apart can therefore precede a different fallback centre. For a completed pan, wait for `legatumMap.visibleCamera` to equal the requested x, y and zoom. For loss during a deferred frame, assert that the player keeps the last shown view.
