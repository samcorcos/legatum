## 2026-12-31: Timing two builds on a busy machine (#4543)

- One build after the other said that a change was 11% slower, in three runs of three. It was not: two copies of the same build then differed
  by up to 12%, because other work on the machine came and went.
- What works: load all builds at once, stop all but one (`SIGSTOP`), and let the next one run (`SIGCONT`) every 0.8 seconds. They then share
  the same minutes and the same load. Two copies of one build agreed within 1% in a still view and 4% in a moving one. Always time a second
  copy of master too, or the noise is not known.
- Compare medians. The frame in which a build was stopped counts the whole pause.
- Every number that a vertex shader hands to the pixels is paid for by every pixel of everything drawn with it. What only a few models need
  goes into an output of its own (`Growing` beside `Solid` in `models.wgsl`).
- The native drawing tests call the board directly and skip the checks at the page's door (`crates/map-web/src/guard.rs`). A pack of a new
  kind passed all of them, and the page would have refused it. `ffi_stress` reads every pack in `assets/tabletop`, so run it with the new
  pack in place, and open the real page once.
