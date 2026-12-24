# A supply of 0 does not mean no deposit

An empire that leased out all of its Iron read "you have none yet" and "no deposit inside your borders yet", and was told to bring a deposit in although it held one. Three things bring supply to 0 while deposits stay: a Levy, a lease of all of it, and an enemy standing on the tile.

- To ask whether some source still gives supply, use `supplies_any` / `suppliesAny` (a positive row in `SupplyView::supplied`), not `supplied.total > 0`. Check for a Levy first: it has its own line.
- In the engine, `shortage_text` compares `supplied` with `supplied_ignoring_levy`.
- During a Levy of Iron the advisor gives no Iron tip: the Levy takes new Iron too, so no step would help.
- Still on the total: the turn report's shortage line (`format.ts`, `report/event.rs`). Its event carries only the total.
