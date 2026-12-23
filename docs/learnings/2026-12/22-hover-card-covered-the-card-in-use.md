# The hover card covered the card in use because panels cost the same (2026-12-22, #2532)

At 1000x600 the strike forecast covered the aircraft's own card, Strike button and target list included. The sidebar is
several boxes (its wrapper, the race dock, the ribbon), and `placeCard` charges for each one. Every spot beside the city
added up to more than the one box on the left, so the aircraft's card was the cheapest thing to cover.

The selected unit's or aircraft's card now has its own weight (`CONTROLS` in `app/src/map/placeCard.ts`), above several
edge panels and below the unit itself. If a card lands somewhere odd, log the boxes it was given before changing the
weights: a wrapper counts even where it is transparent.

**Follow-up (#2539):** a flat weight ties every spot that touches the card, so the first one tried won, often covering all of it. The weight now also grows with the share covered. A narrower forecast only helps where nothing is cut off by it: the hover forecast now tries 300 px for that case (`23-narrow-forecast-beside-unit-card.md`).
