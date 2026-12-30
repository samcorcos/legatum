**AlphaZero tactical pilot (Refs #4320, 2026-12-30): stopped, nothing shipped.**

- **Goal:** an AlphaZero-type player at least as strong as Live Hard. This pilot checked whether a larger test of a second tactical decision, three turns after the first, was feasible.
- **Setup:** engine `4919c2af`, all six seats on Live Hard, 16 positions from 17 maps, 55 first plans. Each plan ran 12 turns with eight sets of AI seeds.
- **Result:** 8 of 16 positions kept a shared alternative at turn three, exactly the minimum. The number of original cities held at turn 12 never varied between seeds, on any plan. At least 4 positions had to vary.
- **Why stopped:** the repeats gave no independent evidence for the [planned split-seed test](https://github.com/samcorcos/legatum/issues/4320#issuecomment-8230098456).
- **Limits:** the pilot observed later choices without executing them, so it cannot say whether a second decision helps.

[Full result](https://github.com/samcorcos/legatum/issues/4320#issuecomment-8230307009).
