# 2026-12-22: Native session tests that compare map marks turn the advisor off

`a_banner_fades_only_over_the_selected_unit` failed once in CI and passed locally. It compares the map's marks before
and after a selection. The advisor's plan comes from a background thread, so its mark appears only if the plan is
ready between the two reads. A test that compares whole `Marks` sets `s.advisor.enabled = false` first (PR 2632).
