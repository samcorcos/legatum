# A queue edit counts the whole queue as a new order (2026-12-30, #4189)

`editOrders` shows the refusal of every order that changed. Production is one `SetProductionQueue` order per city, so
adding a second build replaces the order, and a refusal of the first build came back as a red banner although the player
had just dismissed it. With `'queue'` feedback,
`store.ts::editOrders` now leaves out a refusal the same city's queue already had, but only when the edit just added
builds at the end (`orders.ts::extendsQueue`). Comparing the message alone is not enough: the engine names only the first
refused build, and two Farms on different tiles give the same words, so removing the first hid the second's refusal. The
city panel still shows the refusal under Now producing.
