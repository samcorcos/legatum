# The Settle site card collapsed to 26 px at 1000x600

At 1000x600 with the advisor card up, clicking **Best spot** left the "Place for a city" card 26 px tall: neither side of the site fit (the unit panel, advisor card and Settle legend fill the left and centre, the seat bar the right), and the centred fallback in `MapCanvas.tsx` squeezed the card between the advisor card (bottom about 273) and the legend (top about 271) with no minimum.

- Now, when the centred slot is under 160 px, `clearBand` (`app/src/map/clearBand.ts`) scans the map for the tallest clear 320 px column, off the hex first, then over it.
- The `.seatbar` box is an invisible column down the whole right edge (736-984 x 62-590 at 1000x600); only its children are drawn. Treating the box as an obstacle hid a 200 px free band and pushed the card onto the Best spot tile, so the band search uses `.seatbar > *`.
- The card cannot simply cover the advisor card or the legend: it lives in the map wrap at z-index 10, while the advisor card (fixed, 65) and the open Settle legend (67) sit above it, so it would be drawn underneath them.
- The existing settle-lens e2e passed on the broken build because its fixture leaves the advisor off; the new case in `app/e2e/settle-lens.spec.ts` turns it on and fails at 26 px without the fix.
- Not fixed here: on a 390x844 phone the Settle legend still sits on the card's heading (the phone path returns before this placement code).
- A 160 px card still hid **Preview move to this site** below its fold, and the first e2e missed it: the fixture's Settler stood on the Best spot tile, where `MapCanvas` renders no Preview button. The case now moves the Settler two tiles off (`settlerAwayFixture`) and asserts the button, at 1000x600 and 1440x900, advisor on and off.
- The button now sits in a sticky `.settle-preview` footer. A box-shadow mask (the `.confirm-order` trick) does not work on a `.btn`: its `clip-path` clips the shadow, so scrolled text showed in the card's 12 px bottom padding under the button. The same clip means the `.confirm-order` shadow fade has never painted.
