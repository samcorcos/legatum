# 2026-12-22: Native session tests that compare map marks turn the advisor off

`a_banner_fades_only_over_the_selected_unit` failed once in CI and passed locally. It compares the map's marks before
and after the selection moves to a twin unit. The advisor's Hard plan comes from a background thread, and `call`
collects it only once it has finished. So the machine's speed decides whether the `select_unit` call already has the
plan, and with it which tile the advisor rings for that selection. A test that compares whole `Marks` across a
selection change sets `s.advisor.enabled = false` first (PR 2632).
