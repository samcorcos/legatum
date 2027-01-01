## 2027-01-01: the advisor's bubble covered its ring in every game, and the test saw it one time in five (#4937)

- The ring round a control pulses: `@keyframes advisor-ring` scales it by 12%. On a small button that is a few pixels. On a build row 302 px wide it is 18 px on each side, so the ring swings between 327 and 345 px while the bubble starts at 336, the city panel's edge.
- The bubble was placed clear of the button, not of the ring. At 1000x600 it covered the end of the pulse in 40 of 40 recorded runs on turn 1. At 1440x900 it never did.
- The browser test measured the ring at whatever moment of the pulse it arrived, so it failed only when that was near the widest point (3 of 15 runs).
- Now the words keep clear of the ring at its widest (`widestRing` in `Advisor.tsx`), and the test stops the pulse there before it measures. His painted figure still keeps clear of the control only: he stands on the turn button's edge, and would vanish on every "end turn" step otherwise.
- A browser check of something that moves must choose the moment it measures. A check that fails sometimes can be a fault that happens every time.
