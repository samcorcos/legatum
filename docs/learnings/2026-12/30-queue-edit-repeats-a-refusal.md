# A queue edit counts the whole queue as a new order (2026-12-30, #4189)

`editOrders` shows the refusal of every order that changed. Production is one `SetProductionQueue` order per city, so
adding a second build replaces the order, and a refusal of the first build came back as a red banner although the player
had just dismissed it. With `'queue'` feedback, `store.ts::editOrders` now leaves out a refusal the seat already had. The
city panel still shows it under Now producing.
