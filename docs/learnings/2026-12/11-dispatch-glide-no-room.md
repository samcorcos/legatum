## 2026-12-11: A "keep the city clear" glide must check every panel, and stay put when nothing is free

- Change: the after-turn campaign dispatches (stalled, fallen) share the offer's `useClearOf` glide in `app/src/ui/Campaigns.tsx`.
- Bug found in review: when neither side spot was free, the glide fell back to the nearer one anyway. At 1000x600 with a unit card open (free map between the unit card's right edge at 336 px and This Turn at 704 px is 368 px for a 280 px card, minimap under the card) that parked the city under the unit card: worse than not moving. A test that only checked the banner against the card itself passed while the city was hidden.
- Rule: try beside the card, then below it, testing each spot against every panel at that spot's own height; if none is free, do not move the map. Tests of a glide check the banner against the side panels too, and take screenshots only after the camera has stopped (`settled` in `app/e2e/campaigns.spec.ts`).
