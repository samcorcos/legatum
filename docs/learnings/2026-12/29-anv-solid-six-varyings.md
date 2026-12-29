## 2026-12-29: Intel UHD 770 / Mesa ANV nondeterminism above 6 `Solid` varying locations

PR #4093 (`c40fb50d1`), #3816, #3588. Supersedes the open "The cause is not known" hardware note in `docs/learnings/2026-12/28-3d-page-paint-depended-on-its-place.md`.

- **Measured hardware and driver.** The Intel hardware measurements below are specific to **Intel UHD Graphics 770** (`/dev/dri/renderD128`, Alder Lake-S Gen12) on **Mesa 25.2.8 ANV Vulkan 1.4.318**. This note records the observed threshold on that hardware/driver stack rather than claiming a universal GPU limit.
- **Symptom and bisect.** With `struct Solid` in `crates/render/src/board/models.wgsl` declaring 9 varying locations (`@location(0..8)`), repeated draws of an unchanged board flipped occasional model pixels (`5/39` draws / `9` unique pixels on v0 and `4/39` draws / `3` unique pixels on v1 on baseline `origin/master`), failing strict 0-diff board tests (`a_game_that_grew_looks_like_the_same_game_opened_afresh` failed on the first run).
  - Skipping `models.draw` eliminated all flips (`0/39` on both views), whereas skipping ground, shadows, or finish, toggling depth compare or back-face culling, and toggling 11 Mesa/ANV debug flags still flipped.
  - A minimal 5-line fragment shader with no textures or loops reading all 9 `Solid` varyings flipped on `28/29` draws (`19` unique pixels).
  - Sweeping active `Solid` varying locations showed an abrupt cliff between 6 and 7:
    - 4, 5, or 6 locations: `0/99` draws differed on both views.
    - 7 locations (`0..6`): `29/29` draws differed (`66` unique pixels on v0) and `28/29` (`48` unique pixels on v1).
    - 8 locations (`0..7`): `21/29` (`78` unique pixels on v0) and `29/29` (`37` unique pixels on v1).
- **Rule / invariant.** Keep `struct Solid` in `crates/render/src/board/models.wgsl` within **6 varying locations (`@location(0..5)`)**, guarded by `solid_stays_within_six_varying_locations` in `crates/render/src/board/models.rs`.
  - Keep `ruffled` at full `f32` precision in `@location(4) @interpolate(flat) foot: vec4f` (`foot.w`, `1.0` for riders) and multiply unpacked RGB by `foot.w` in the fragment shader, because wind brightening can exceed `1.0`.
  - Pack flat bounded per-instance fields into `@location(5) @interpolate(flat) packed: vec4u`: `owner.rgb` and `tint` via `pack4x8unorm`, `fires` as `u32`, and town `windows` (`start`, `count`) as `u16x2`.
- **Observed post-fix results.**
  - Repeated draws of an unchanged board on Intel UHD 770: `0/596` flips (`0/149` each across v0, v1, `YamRelayStation 0 (sight None)`, and `Pasture (pillaged)`).
  - `5/5` consecutive passes on all 4 affected Intel GPU board tests (`water_moves_at_the_wonders_somebody_built`, `land_just_found_comes_softly_out_of_the_fog`, `a_work_is_worked_only_in_sight`, `a_game_that_grew_looks_like_the_same_game_opened_afresh`), with 0 skips and unchanged pixel limits.
  - Independent reviewer verification on Intel UHD 770 passed all 4 regressions, the remaining `#3588` Intel cases (grown vs fresh, unseen land, switching players), and the full non-nightly suite (`260` lib + `60` board tests, 0 missing-GPU skips). Hosted Mesa CI passed both render-3d groups on #4093.
