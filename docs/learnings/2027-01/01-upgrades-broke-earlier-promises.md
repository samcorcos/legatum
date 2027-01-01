## 2027-01-01: An upgrade could spend Gold an earlier order had promised

- `pendingSpend` counted purchases and upgrades only. Gold for a city purchase, a gift, a deal or an early exit from an Alliance, and materials in a deal or a sale by hand, are promised by the order and paid later, so its `available` still showed them as free.
- The unit card, the hangar, the Army window and the Empire view's Army section all read `available`, so an upgrade could make the engine refuse an order the player gave first.
- Wrapping the result in each caller was wrong twice: the callers that forgot (the turn button's list, two advisor tips) disagreed with the unit card, and the wrapper refused upgrades the engine accepts. Promises are paid after the city orders, so material a city frees this turn covers them first.
- `available` now keeps promises for upgrades and Siege, in one place (#4798). City purchases may still spend promised Gold, as in the engine.
- An aircraft's posture (`airHeld`) is not an order. Removing an order does not bring it back unless the edit remembers it (`airWing.ts::holdAfterEdit`). A `Hold` can come from an earlier turn: check its `turn` before you copy its `planes`.
