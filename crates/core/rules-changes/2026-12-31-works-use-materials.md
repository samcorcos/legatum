# Works use materials

Every works uses materials each turn it runs (`industry::recipe`, `stockpile::Works`): a Forge 2 Iron and 1 Coal for 3 Steel, a Munitions Works 2 Niter and 1 Iron for 3 Munitions, a Factory 2 Steel and 1 Coal for 3 Machines, a Chip Fab 2 Silicon and 1 Machines for 3 Microchips, a Haber–Bosch Plant 2 Coal and 1 Iron for 3 Niter. A works without a whole turn of materials waits. It leaves alone what builds have set aside and what the next build in each queue costs.

Costs: Forge 40 Iron and 20 Coal, Munitions Works 40 Niter and 20 Iron, Fertilizer Works 20 Niter and 10 Coal. Road support no longer needs free Steel.

`TechId::Mining` (Industry only, Ancient, 28 Science) reveals Iron, and Iron Working needs it and reveals Coal. Without Industry it is out of the tree and every empire starts knowing it. An older position that knows Iron Working learns it. Steam Power adds 1 a turn to Iron and Coal deposits, Electricity 1 to every deposit.

Deposits hold more: Small 50, Medium 100, Large 200, Vast 400 (`DepositSize::holds`).

`StockpileView` has `coming`, `used`, `saved` and `works`. `PlayerView` has `stock_plan`, what the forecast is worked out from.
