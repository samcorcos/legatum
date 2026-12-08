# Hard default on: no Era I fodder when strategic supply runs out (2026-12-08)

`no_obsolete_supply_fallback` (#1136) is now 1 on Hard. The 300-game paired screen that shipped it opt-in was flat (+1.0 pp, p = 0.79). A paired screen swaps the gene in every seat at once, which likely hides a gain that comes from out-producing neighbours. Matched head-to-head runs, gene seats against plain seats in the same lobbies via `--opponent-params`, showed it: 259 vs 213 wins on 480 games and 517 vs 434 on 960 fresh seeds (p = 0.008), with the human-win checkpoints and Proxy-vs-Hard neutral. Lesson: for a gene whose effect is relative army quality, screen it head-to-head, not only as a paired all-seats swap.

Not measured directly: the sim reports no per-era unit-production count, so fewer obsolete builds is inferred from outcomes.
