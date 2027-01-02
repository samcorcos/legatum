# Pacing ground pages and marks uploads during the first zoom (#4904, 2027-01-02)

After [#4963](01-zoom-marks-upload.md), #5002, and #5202 removed shader compilation
and 100+ ms marks readbacks during the first 1.25× to 4.8× zoom on Intel UHD 770
(1440×900, High, turn 20), frame gaps during the zoom still reached 124–201 ms
with an 83–88 ms median (~12 FPS). Profiling attributed the remaining delay to
three causes:

- **Full ground-page batches on every zoom frame, painted edge-first.**
  `Board::draw` kept painting `pages::shown` (14 pages/frame) throughout a
  2-second zoom (316–344 pages total), pushing 2-in-flight GPU completion to
  145–236 ms. Because `Pages::want` was iterated in reverse `(level, x, y)`
  order, outer bottom-right ground painted before the view centre (`view.aim`),
  wasting pages that scrolled off-screen milliseconds later.
  - *Fix:* `pages::zooming(density)` caps finer ground pages during active zoom
    (`2–6` by density) while keeping coarsest (`LEVELS - 1`) and stale pages
    uncapped (`EACH`), and sorts capped finer pages coarsest-first then nearest
    `view.aim` first.
  - *Trade:* mid-zoom outer ground stays slightly softer for a moment while
    moving, then `pages::shown` resumes full speed as soon as the zoom stops
    (recovering within ~7 frames at 1440×900).
- **Stacking ground-page batches on pack or marks upload frames.**
  A close-up pack (`install_pack` / `install_close`, 11 mip passes) or marks
  page (`install_page` / `take_page` / `finish_page`, 12 mip + line-finding
  passes) already loads the graphics queue. Deferring optional finer ground
  pages (`most = 0`, while keeping `Pages::waiting()` true) avoids colliding
  both batches on one frame without slowing initial map opening (`self.opening`).
  Clear `marks_uploaded` unconditionally before combining with `took_in` so a
  frame that receives both does not also hold back the following frame.
- **Marks sharpness vs. frame gaps on slow-copy platforms.**
  On Linux with Intel graphics (`frequentReads`), six synchronous `~2663×1827`
  `TablePage` repaints during a 2-second zoom cost 92–107 ms on the main thread
  plus six 12-pass mip submits. On macOS Metal, synchronous marks copies are
  already direct GPU copies (0 ms median), so tiled painting must stay gated to
  `frequentReads`.
  - Keep the stretch cap at `LOOSE` (`1.6×`): an unbounded `covers()` guard let
    borders stretch up to 3.84× mid-zoom and stay soft for seconds after stopping.
  - Paint `448×448` tiles (~1–1.5 ms each on integrated Linux graphics) to a
    per-frame time budget (`4 ms`) rather than a fixed count, and immediately
    drop any in-progress job that cannot serve the final zoom within `STRETCH`
    (`1.25×`) once zooming stops.
  - Hand off completed zoom-only tiled pages via `take_page` (not `keep_page` /
    `finish_page`) so `Ground::shared` stays false and subsequent hover or
    selection `install_page` updates reuse the existing GPU texture in place
    instead of reallocating a fresh texture on every mark change.
