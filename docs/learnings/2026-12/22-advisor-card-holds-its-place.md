# 2026-12-22: the advisor's card followed the map while it panned

Issue 2131. `Advisor.tsx` works out the card's place every frame from what is on screen now. Some of the places it tries
are "just below that banner", so the card crept along with the map: a slow drag of 60 steps moved it 31 times at
1440x900 and 59 times at 1000x600.

Now it keeps its place while it covers nothing. While the map moves (and for 0.4 s after) it may also slide over a
banner, a named unit or the map tools, but never over what the step is about; once the map rests it is placed as before.

- **"Stay while clear" alone was not enough.** In a small window no place clears everything (the card always covers the
  map tools), so such a card never counted as clear and kept moving.
- **"Stay while no worse than when it settled, after 0.6 s" was worse.** A slow load outlasted the 0.6 s, so the card
  settled over the player's own city. After the window shrank, a card outside it covered nothing, so it stayed there.
  Tie the exception to the cause (the camera moving), not to elapsed time, and check the window's edges first.
- A narrower card (320 px from 961 to 1100 px wide) clears the city panel at 1000x600. It still covers much of the
  minimap there with a city open and Age cards ready: no free place is tall enough.
