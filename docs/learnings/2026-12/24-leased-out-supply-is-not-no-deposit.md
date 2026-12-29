# A supply of 0 does not mean no deposit

An empire that leased out all of its Iron read "you have none yet" and "no deposit inside your borders yet", and was told to bring a deposit in although it held one. Leasing everything out, an enemy on the tile or an ungarrisoned occupied city can leave a deposit with no available supply.

- To ask whether some source still gives supply, use `supplies_any` / `suppliesAny` (a positive row in `SupplyView::supplied`), not `supplied.total > 0`.
- Build refusals and shortage events share `zero_supply_reason`. Only working deposits count toward leases.
- Read the cause from the resolved event in both reports. A deal can change before rejoin. A missing reason on a zero total means only the totals are safe to show.
