// The native pages the screenshot tour opens (run.sh; mobile/README.md). One line per page: its file name, how to open it, and
// what is true once it is on screen (the tour fails when that never happens). `save` names a file in
// crates/wasm/tests/fixtures/saves; `save: nil` stays on the title. `map: true` waits for the map's
// paintings, for a page that does not cover the map; `keeps: true` starts from what the page
// before it left. Another file here can hold more pages, in a `let <name>: [TourPage]` of its own.
let tourPages: [TourPage] = []
