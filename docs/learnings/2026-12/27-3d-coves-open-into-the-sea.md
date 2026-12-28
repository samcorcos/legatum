## 2026-12-27: a wonder's own water on the 3D map has to be part of the board's shores

- **What was wrong:** Ha Long Bay was a round blue patch in its hex. The board treats its hex as land, so sand, a shoreline and a
  coloured edge ran round it, even where the hex beside it was open sea.
- **Why paint could not fix it:** the shores are one distance field sent by the page. Water, foam, the wet edge and the ground's height
  all read it. Anything painted on top keeps the shore that lies under it.
- **What changed:** `Land::open_bays` lowers that field inside the hexes of Ha Long Bay and the Giant's Causeway (`wonders::bay`), toward
  each side where the seat knows there is sea, and leaves an uneven shore on every other side. It keeps the page's own values, so
  the shores return when the page tells them again. A side the seat has not seen stays closed: open water there would tell it what
  lies in the next hex.
- **A road keeps its ground:** the strip under a road round the hex stays land, or the road runs through the water.
- **A shore on every side needs a gentle slope.** With the board's usual bank the Causeway's pool read as a crater. Its water now rises to
  the land over nearly half as much distance again (`wonders::bay`). Ha Long Bay keeps the
  steeper bank, because its cliffs stand at the water.
- **Look before you `take()`.** `open_bays` took the land's sight out with `Option::take()` before it checked that any shores had come, then
  returned early. Everything that is hidden or stopped out of sight was drawn as seen. Three drawing tests far from the water caught it.
- **Thin paint shows what the board thinks is under it.** Every natural wonder's hex counts as bare rock, so that borders don't tint it. When a
  wonder's paint fades out at its edge, that rock came through as purple patches. `ground.wgsl::painted` now lays open ground there.
- **A script that changes a finished pack must start from its own source.** `bay.py` bent Ha Long's isle inside the published pack, so each build
  bent it again. It now starts from `halong.npz`. The check: run `natural_wonders.py` twice and compare the files' hashes.
- **One number of the shores means two things.** It is the depth of the sea, but in a river inland it is the way the river runs
  (`27-rivers-know-which-way-they-run.md`). `Bay::opened` wrote a depth over all it lowered and would have turned the rivers beside a bay.
  Whoever lowers the shores leaves that number alone inland (`CLEAR_OF_SEA` in `land.rs`), and sets a new depth where a river's texel becomes sea.
