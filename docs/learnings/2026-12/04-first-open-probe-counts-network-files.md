# The first-open probe counts only files that came over the network (2026-12-04)

After the tech tree's pictures were warmed first (PR 769), the nightly still flagged the tree: 69 files, but only 51 KB and 483 ms. 60 of those files were pictures the browser already held, so they cost the open nothing. `tools/perf/first-open.cjs` now reports those as `cached` and counts a request only when bytes arrived (tree: 2 requests, 77 cached).

The same night the peace terms screen stopped opening in the probe: the diplomacy redesign (PR 808) replaced the `terms` takeover with the deal table (`mode: 'deal', kind: 'Peace'`, test id `deal-table`). A probe opener that sets store state directly breaks silently when the state's shape changes; the nightly's "could not be opened" flag is what catches it.
