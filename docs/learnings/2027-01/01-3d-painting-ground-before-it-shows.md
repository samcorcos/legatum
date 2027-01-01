## 2027-01-01: New ground is what made panning slow on High, and where the rest of the wait is

Measured on High, 1440x900, Intel UHD 770, a late save, panning at 600 screen pixels a second (issue 3820).

- **Painting a page of ground takes the chip about 3.3 ms**, and up to 32 were painted in one picture. 98% of the pictures that took more than 80 ms were
  painting. Without that work the 95th percentile was about 40 ms rather than 135 to 150 ms.
- `Ahead` in `pages.rs` now paints the ground a steady view is about to reach, a little in each picture. A view that turns, zooms or jumps cannot be
  foreseen, so `shown` also limits a picture to 14 pages (28 on a screen with twice the pixels). Ground with no paint at all, and ground whose paint is out
  of date, still has the full 32.
- **Look ahead by time, not by distance.** With a fixed distance, a view that only swayed by 48 units painted about 150 pages, most of which it never showed.
  Master, which paints only what is in sight, painted 5 in all. `PICTURES` bounds it: what the view covers in 24 pictures at its present pace.
- **The limit makes it quick, and painting ahead keeps the ground sharp.** In the browser, painting ahead by itself lowered the 95th percentile by 18%, and both
  together by 35%. The limit by itself was tried only in a model of the page choice: as quick as both, but with coarser ground in sight for 12.8 of 25 s, where
  master has 6.8 s and both together 7.4 s.
- **The places for pages are the limit, not how far ahead to look.** A view of mountains, or any view at twice the pixels, can want all 640 places, and then
  there is no room for what comes next. Looking twice as far ahead changed almost nothing. Each 64 more places cost about 22 MB.
- **Try such a change outside the browser first.** `view.rs` and `pages.rs` need only `glam`. Compiled by themselves with the save's own mountains and hills, they
  gave master's page count to within 16% and showed in three seconds which limit would pass.
- **The time between two calls from the page is not the time between two pictures.** The browser takes two pictures at once, so the page's own gaps alternate
  between 15 and 190 ms. Compare when the chip finishes each picture instead.
- **Most of the long waits that are left are not painting.** In most gaps of more than 150 ms the chip did no work for the page for 110 to 200 ms. The server was
  busy, so this is not explained yet.
