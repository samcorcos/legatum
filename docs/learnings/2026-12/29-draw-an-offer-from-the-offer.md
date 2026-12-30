# Draw an incoming offer from the offer itself (2026-12-29, #4151 review)

`WarFront.cities` lists the occupied cities and the free ones **you** may ask for. A free city of yours that an enemy asks for is only in the offer's own `settlement.claims`. The peace table drew its rows from `WarFront.cities`, so Accept could give away a city that no row showed.

- Read an offer's cities with `limitedWars.ts::offerClaims` and its conquests with `offerBacklash`. Use `WarFront.cities` only for your own draft. Core refuses a draft that offers a free city of yours.
- `negotiation/termsMatch.test.tsx` reads the rows off the screen and compares them with the order, for every kind of deal. Add a case there for any new term.
