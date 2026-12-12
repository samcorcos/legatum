# The Settle site card collapsed to 26 px at 1000x600

At 1000x600 with the advisor card up, clicking **Best spot** left the "Place for a city" card 26 px tall: neither side of the site fit (the unit panel, advisor card and Settle legend fill the left and centre, the seat bar the right), and the centred fallback in `MapCanvas.tsx` squeezed the card between the advisor card (bottom about 273) and the legend (top about 271) with no minimum.

- Now, when the centred slot is under 160 px, `clearBand` (`app/src/map/clearBand.ts`) scans the map for the tallest clear 320 px column, off the hex first, then over it.
- The card cannot simply cover the advisor card or the legend: it lives in the map wrap at z-index 10, while the advisor card (fixed, 65) and the open Settle legend (67) sit above it, so it would be drawn underneath them.
- The existing settle-lens e2e passed on the broken build because its fixture leaves the advisor off; the new case in `app/e2e/settle-lens.spec.ts` turns it on and fails at 26 px without the fix.
- Not fixed here: on a 390x844 phone the Settle legend still sits on the card's heading (the phone path returns before this placement code).
