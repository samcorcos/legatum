## 2026-11-29: Result layouts need width constraints as well as height tiers

- The result reveal's tall-window media query (`min-height: 760px`) enlarged portraits to 230px and kept the two-column layout even on a 390×844 phone. Fixed-width score columns then squeezed faction names into single letters and clipped the title and actions (#494).
- At phone widths (≤600px) the portrait and ribbon now sit above the full-width result; compact score columns keep both the progress bar and VP number, and the stage scrolls vertically rather than widening the page. Found by ChatGPT in Draft #477 and extracted on its own.
- `e2e/tour/post-game.spec.ts` now checks settled victory, team victory, defeat and observer results at 390×844, 1000×600 and 1440×900: title, reason, standings and the primary must fit with no horizontal text overflow. A height-only tier is not a phone layout; inspect the screenshots too.
