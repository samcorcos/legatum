## 2026-12-30: A tour that needs an AI price must ask the engine for it (#4206)

- **A saved turn does not fix a price.** The priced Peace tour opened turn 203 and expected the Mongols to ask for Gold. AI changes made that Peace
  free, and the test then failed on the tip's wording, which hid the cause.
- **The tour now plays on until the price exists.** `pricedPeace` in `app/e2e/tour/advisor-treaties.spec.ts` ends up to 8 turns and stops at the first one
  where the Hard plan offers Peace and the engine's quote is above 0 Gold. If there is none, it fails with the offer and price on each turn.
