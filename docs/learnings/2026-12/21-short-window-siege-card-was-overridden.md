## 2026-12-21: the short window's two-line siege card had been switched off by later rules

- **Symptom (#2320):** at 1000x600 with a city under attack, This Turn took 264 px and left the race column 74 px, so only the "Age cards" heading showed. `e2e/race-panel-late.spec.ts` failed at that size.
- **Cause:** `siege.css` already had a two-line card for windows up to 640 px tall. The `.right-sidebar .siege-*` rules in `sidebar.css` have higher specificity and no height limit, so they brought the full card back at every size. The `max-height: 44vh` for siege alerts (#2184) then made room for the wrong card.
- **Fix:** those overrides apply only from 641 px up. The card is 65 px instead of 199 px, and the race column gets 135 px. Its text is 12 px or larger, and hovering the facts line gives who is attacking and the full forecast.
- **Lesson:** a selector scoped to a container (`.right-sidebar .x`) beats a component's own media query. When restyling a component inside a container, give the override the same height or width limits, and measure the box at 1000x600.
