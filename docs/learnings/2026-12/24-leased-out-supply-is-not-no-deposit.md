# A supply of 0 does not mean no deposit

An empire that leased out all of its Iron read "you have none yet" and "no deposit inside your borders yet", and was told to bring a deposit in although it held one. A Levy, leasing everything out, an enemy on the tile or an ungarrisoned occupied city can leave a deposit with no available supply.

- To ask whether some source still gives supply, use `supplies_any` / `suppliesAny` (a positive row in `SupplyView::supplied`), not `supplied.total > 0`. Check for a Levy first: it has its own line.
- Build refusals and shortage events share `zero_supply_reason`. Use the current allocation’s synthetic Niter for the Levy check and only working deposits for leases.
- During a Levy of Iron the advisor gives no Iron tip: the Levy takes new Iron too, so no step would help.
- Read the cause from the resolved event in both reports. A later Levy or deal can change before rejoin. A missing reason on a zero total means only the totals are safe to show.
