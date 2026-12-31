## 2026-12-31: a page from an older build loads today's 3D models

- **Cause:** a deploy keeps the older builds' code and art (`assets/`, by `tools/release/carry-assets.mjs`), but the 3D
  models under `map-gpu/board/` have one address for every build. A tab left open, or a save opened at `v/<id>/`, runs
  its own renderer on the newest models. Until #4796 the part of a manifest that says how a unit walks (`gait`,
  `crates/render/src/board/march.rs`) refused a field it did not know. #4473 added `twice` there, so builds from before
  it can't read a model that uses it. Builds with #4796 leave out what they do not know, so there a unit may walk
  slightly wrong. A misspelled field inside `gait` in our own packs fails a test
  (`unknown_gait_fields_are_let_through_but_not_in_our_own_packs`).
- **Evidence (#4794):** three older builds on the public site, changed from 2D to 3D on turn 1. Builds `5822c38` and
  `937992b` showed the 3D map, every file they asked for came, and no refused model was logged. Build `d3d2037`, from
  before #4473, refused `unit-foot` and `unit-scout` (`unknown field "twice"`). Its 3D map ran, and the console was the
  only place that said so.
- **An ordinary deploy is fine:** a page opened on build `46acefe` before the deploy of `7f22e05` chose 3D eight minutes
  after it. All 36 files it asked for came, its own `mapSurface` script included, which the new build does not have.
- **When testing an older build:** a new game started at `v/<id>/` moves to the newest build. Answer `versions.json`
  with a list that starts at the old build until the game has begun, and check which `assets/index-*.js` the page runs.
