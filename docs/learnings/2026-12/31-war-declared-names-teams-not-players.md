# 2026-12-31: `WarDeclared` says which team declared, not which player (#4450)

`WarDeclared.relation.declarers` holds teams. A War your teammate declared, or one your coalition started for you, looks the same as your own. The only way to tell is the player's own `DeclareWar` orders, which are still in the store when `deriveTurn` runs (`store.ts`, passed to `alarmsForTurn` as `ordered`). When the orders are missing, the alarm stays, so no news is lost.

A turn can also carry two declarers (both sides declared at once). A check like "my team is not a declarer" then misses the other side's declaration, as the alarm and the `warDeclared` sound both did.
