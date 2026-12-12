# The supply table rebuilt its rows from deposits and dropped the core's other rows

2026-12-12, #1656. `SupplyChips.tsx::depositRows` renamed each deposit by its tile but returned only those rows, so the core's later rows in `SupplyView.supplied` (imports, exports, "Given up for the Levy until turn N") vanished and a Levy read as "3 + 3 = 0". The core always lists one row per deposit first, in the same order as `SupplyView.deposits`, so the extra rows are `supplied.parts.slice(deposits.length)`. Any view that relabels core breakdown rows should keep the ones it does not relabel.

The Levy check must count the same supply as the Levy row: own deposits plus net imports before the deduction (core `levy_text`), and in the app any positive row before the Levy's own (`levyUntil`). Checking deposits alone gave an import-only empire under a Levy the "find a deposit" advice.
