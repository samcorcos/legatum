## 2027-01-01: A refused order stays in the order list

- `useGame.orders[seat]` still holds an order the engine or the host refused; only `errors[seat]` says so, by its index. Two review rounds of the Trade section (#4798) found screens that counted one as real: "Buying 10 Iron", a standing sale "paused" by it, and Gold or stock it had not taken.
- Code that shows or counts queued orders filters them with `acceptedOrders(orders, errors)` from `orders.ts`, and looks up one order's reason with `refusalOf`. Code that replaces or cancels an order uses the whole list, because a refused order still holds its place.
- A guard against a second click that compares the orders in the click handler misses a form: the browser submits it after the click's handlers have run. `swallowSecondClick.ts::guardOrderClick` waits for the order change instead.
