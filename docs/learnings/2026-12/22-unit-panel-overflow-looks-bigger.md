# A 5 px overflow in the unit panel measures as 31 px

Date: 2026-12-22
Issue: #2656.

- **Cause:** #2626 changed the promotion texts from "vs units" to "against units". Shock wrapped to a second line in its half-width button, and the unit panel at 1000x600 scrolled again. No pull request check caught it: `e2e/tour/unit-panel.spec.ts` runs only in the nightly suite.
- **The measurement misleads.** As soon as the body overflows, the "Scroll for more unit actions and details" line appears and takes about 27 px from it. The spec then reports 393 px in 362 px, though the content was only about 5 px too tall. One wrapped line was the whole problem, so look for that before cutting text.
- **Fix:** in short windows the two promotion buttons share the row by the length of their text, not in equal halves.
- **Next time:** after making a rules text longer (`rules.generated.json`), run `e2e/tour/unit-panel.spec.ts`.
