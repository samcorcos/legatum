# Browser tests that measure a box too early fail only on slow machines (2026-12-23)

Two nightly failures were sizes read before an animation ended. The lobby slides up for 0.5 s (`rise`), and a fixed 600 ms
wait still caught it 1 px low. A tapped button is drawn at 0.97 scale until its press animation ends
(`feel/pressFeedback.css`), so a 44 px tab read as 43. Both passed on a faster machine. Poll the measurement
(`expect.poll`) instead of waiting a fixed time, once you know which animation moves the box; polling without knowing
can hide a real overlap.
