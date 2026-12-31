**A Biplane that can't upgrade no longer counts as a guard Fighter (`production.rs::guard_fighters_missing`, #4418, 2026-12-31, at every level, no new parameters).**

Once a city can build a better Fighter, a Biplane counts towards the 5 guard Fighters only if the empire has the materials to upgrade it. After Jet Engines that takes Microchips, and in two games most Biplanes waited more than 3 turns for them (median 27).

Evidence: 1,600 paired Hard games, 6 random peoples. Average real Fighters rose from 2.59 to 2.80. Wins 1,608 with the change and 1,592 without, of 9,600 each (p = 0.62), so we claim no gain in strength. The limit of 5 is unchanged. Details: `docs/learnings/2026-12/31-stuck-biplanes-counted-as-guard-fighters.md`.
