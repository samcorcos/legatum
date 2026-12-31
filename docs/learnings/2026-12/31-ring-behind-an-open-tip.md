## 2026-12-31: A ring in the right place can still be hidden

- The advisor's lesson on selling rings a button ("Sell Iron") inside the resource's open tip. The ring was measured correctly but drawn on layer 70, behind the tip (`.tip-bubble`, layer 100), so nobody saw it. A test that only compared positions passed; the screenshot showed the fault.
- `targetRect` in `app/src/ui/Advisor.tsx` now marks a target inside a tip, and `.advisor-ring--tip` lifts the ring over it.
- To test that a marker can be seen, ask what is on top at its edge (`elementFromPoint`, with the marker's `pointer-events` switched on for the call), as `app/e2e/world-market.spec.ts` does.
- Turn motion off for such a test, and check first that the sampled point lies inside the tip. The ring swells, and at its largest its edge is outside the tip, where nothing covers it: the test could pass with the fault still there.
- Before hiding a group of controls to make room, list everything in it. The console's `.d-tools` holds two links that chips repeat, and Ping, which a human team can reach nowhere else on screen.
