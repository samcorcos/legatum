# Start a test from an open offer, so that it does not wait for the AI

For #4426. Two of the 3D map tests in `app/e2e-hosted/mapSurface.spec.ts` needed an AI empire to act on diplomacy. Now neither does.

- **The attack test** waited for Byzantium to offer Peace after the fight. Its save now holds an open offer from each rival, which the test closes before the attack. The rules refuse a second offer from the same team while one is open, and no AI code withdraws an offer, so no new offer can open over the report.
- **The guest who loses its last city** needed an AI army to take the city and then impose a Peace. The test played up to 20 seeded matches to find one. Now the host's army holds the city from the start, and the host gives the order that ends the war.

**When you edit a save's text,** delete its `archive` as well. The engine refuses a save whose record does not match its state ("saved archive does not match game state").

**How to check that a test does not depend on an AI choice:** build the engine once with that choice removed and once with it made every turn, and run the test on both.
