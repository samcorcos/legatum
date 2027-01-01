## 2027-01-01: An upgrade could spend Gold an earlier order had promised

- `pendingSpend` counts purchases and upgrades only. Gold for a city purchase, a gift or a deal, and materials in a deal or a sale by hand, are promised by the order and paid later, so its `available` still shows them as free.
- The unit card, the hangar, the Army window and the Empire view's Army section all read `available`, so an upgrade could make the engine refuse an order the player gave first.
- Use `deals.ts::lessPromised` on that balance wherever a new order must leave earlier ones standing (#4798).
- An aircraft's posture (`airHeld`) is not an order. Removing an order does not bring it back unless the edit remembers it (`airWing.ts::holdAfterEdit`).
