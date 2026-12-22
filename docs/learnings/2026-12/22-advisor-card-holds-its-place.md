# 2026-12-22: the advisor's card followed the map while it panned

Issue 2131. `Advisor.tsx` works out the card's place every frame from what is on screen now. With a city selected, some
of the places it tries are "just below that banner", so the card crept along with the map: a slow drag of 60 steps moved
it 31 times at 1440x900 and 59 times at 1000x600. Now it stays until it would cover more than it did when it settled:
1 and 0 moves for the same drag.

- **"Stay while clear" was not enough.** In a small window no place clears everything (the card always covers the map
  tools), so a card that had to be fully clear never stayed. Compare with what it covered when it settled.
- The first 0.6 s of a step are left free, because the city panel is still opening.
- A narrower card (320 px from 961 to 1100 px wide) clears the city panel at 1000x600. It still covers much of the
  minimap there with a city open and Age cards ready: no free place is tall enough.
