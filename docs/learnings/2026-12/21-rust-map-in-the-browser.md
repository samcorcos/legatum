# Running the native map renderer in the browser

2026-12-21, issue #2375.

- `crates/render` already compiled for `wasm32-unknown-unknown`, but compiling proves little there: `std::thread`
  spawns, `std::fs` and `Instant::now` build and then fail when called. Search for them; do not trust `cargo check`.
- rayon falls back to the calling thread on wasm, so `par_iter` and `join` work, but a job given to `rayon::spawn`
  sits in its queue until something yields. `crates/render/src/work.rs` keeps its own queue there, which the drawing
  loop empties between frames.
- A worker can wait for a file (synchronous `XMLHttpRequest`), so art stays decoded on first use and nothing in the
  painter had to become async. The page's own thread could not do this without loading all the art up front.
- The hosted build serves the PNG art as WebP and puts small files in the code as `data:` addresses. Decode by content,
  not by file name, and unpack `data:` by hand: the hosted `connect-src` does not allow fetching it.
- An `import.meta.glob` of a git-ignored package gives an empty list when the package is missing, so the app still
  builds and type-checks without it.
- A canvas handed to a worker takes its CSS size from its pixel size, so set its CSS width and height or it is twice
  too big at a device pixel ratio of 2.
