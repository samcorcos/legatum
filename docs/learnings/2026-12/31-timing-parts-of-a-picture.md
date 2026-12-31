## 2026-12-31: Which part of a picture costs the most depends on the chip (#4454)

- **Take a picture apart on the chip that has the limit.** Close to a town, the test server's built-in Intel chip spent about half of the
  extra time on the trodden earth (a shader that works on every pixel) and about half on the houses. On an M3 Max the same ground cost next to
  nothing, and the houses nearly all of it. A saving found on one chip says little about the other.
- **An M3 Max in a browser without a window, or in a native test, runs at one of two speeds, about 1.7 times apart, and changes between them on its
  own.** Two builds timed one after the other can differ by that alone. Let one page switch the parts on and off every second
  while it runs, in random order, and compare the parts with each other.
- **A shader can compile in the browser and be refused by Apple's own compiler.** A constant table of a struct that holds a `vec3f` gives
  "cannot have global constructors". Plain `vec4f` tables compile and draw (#4745). Run one native drawing test on a Mac after such a change.
- **Work that is too long for one picture is easier to split than to make fast.** What fills a large town's gaps took 20 to 24 ms of page
  script on an M3 Max, one slow picture for each town. `Filling::go_on` in `plan/fill.rs` now does a fixed number of tries for each picture. Every try depends only on its own
  number and on what stands already, so the result is the same however the tries are parted (compared over 480 town sites).
