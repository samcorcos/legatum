## 2027-01-01: A refused order stays in the order list

- `useGame.orders[seat]` still holds an order the engine or the host refused; only `errors[seat]` says so, by its index. Three review rounds of the Trade section (#4798) found screens that counted one as real: "Buying 10 Iron", a standing sale "paused" by it, and Gold or stock it had not taken.
- The cause: one list answers two questions. Ask each with its own function from `orders.ts`. What will happen (Gold spent, stock promised, plans) is `acceptedOrders(orders, errors)`. What holds a place, so what Cancel takes back or a new order replaces, is `heldOrder(orders, errors, is)`, which hands over the order together with the reason it was refused. `refusalOf` gives the reason for an order you already have.
- Dropping refused orders everywhere is also wrong. The advisor drops them before it checks which places are taken, and then recommends a button the player can't use.
- A guard against a second click that compares the orders in the click handler misses a form: the browser submits it after the click's handlers have run. `swallowSecondClick.ts::guardOrderClick` waits for the order change instead.
