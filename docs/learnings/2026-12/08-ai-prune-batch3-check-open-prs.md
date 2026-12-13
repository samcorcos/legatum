## 2026-12-08: An always-off gene can still be someone's next experiment (#961, Class B batch 3)

- **Cause.** Batch 3 picked 60 genes that were 0 for every faction on `master`. Four of them were
  not dead in intent: an open India pull request turns `india_diwan_commit`,
  `india_last_office_value` and `settler_travel_penalty` on for Hard India, and the merged #1102
  gene-pool pilot (`tools/sim/fixtures/gene-pool-pilot.json`) screens `walls_garrison_value`
  as a challenger. Cutting them would have broken both.
- **Check before cutting.** Search the candidate names in the open AI pull requests' patches
  (`gh api repos/<owner>/<repo>/pulls/<n>/files`) and in `tools/sim/fixtures/`, `tools/evolve/`
  and `crates/ai/src/fixtures/`, not just in `crates/ai/src`. Keep any gene that a live
  experiment or open PR still uses.
- **Splitting the work.** Five workers each cut one subsystem's genes (settlers, production,
  threat, military, plans) in their own worktree and target dir, with `params.rs` and
  `crates/sim/examples/` frozen so the gene fields still compiled. One central pass then
  removed the definitions, fixed the sim example and JSON fixtures, and merged; the only
  conflicts were adjacent test deletions in `fixture.rs` and the test files.
- **Retired names.** Removed genes are listed once in the `@retired [...]` section of the
  `decision_params!` invocation (`RETIRED_GENES`): saved parameter files that still name them
  load when the value is 0 and fail with a "retired" error otherwise.
  A retired entry may carry serde attributes: `sparta_search_only` keeps its legacy alias
  `oathbound_search_only`, so a file using the old spelling loads at 0 and fails otherwise
  (`params.rs`, `@retired`).
