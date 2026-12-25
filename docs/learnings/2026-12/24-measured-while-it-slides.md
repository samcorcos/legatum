# A tip placed against a sheet that was still sliding in

2026-12-24, issue 2462.

- A nightly phone test failed by 0.7 px. It looked like a test that didn't wait, but the game was slightly off too:
  `Tip.tsx` read the sheet's foot once, so a tip opened during the sheet's 200 ms slide (`m-rise`, 12 px) stayed up to
  4 px inside the foot, instead of 8 px above it. The buttons themselves stayed clear. It now measures again on the
  sheet's or tray's `animationend`.
- **Before adding a wait to a failing layout test, check that what it measures does settle in the right place.** Pause
  the animation at 0, open the thing, `finish()` the animation, then measure: that turns a rare failure into a certain one.
