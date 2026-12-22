# A quarter of Sparta's nearest neighbours die by turn 60, and no single combat rule causes it

**Date:** 2026-12-21 (issue #2303). Rules 163, Hard AI, master `115f8c0c`.

**Finding.** An empire whose nearest rival capital is Spartan is eliminated before turn 60 in 25.7% of games. Removing one of Sparta's three combat rules at a time reduced eliminations from 25.7% to 24.1–24.5% of exposed neighbours, so trimming the phalanx from +5 to +3 would do little.

| Arm (Sparta's rule switched off) | Exposed neighbours eliminated before turn 60 | Saved / newly lost |
| --- | --- | --- |
| Shipped rules | 298 of 1,160 (25.7% ± 2.5) | |
| Hoplite phalanx (+5) off | 284 (24.5%) | 18 / 4 |
| Veteran start off | 281 (24.2%) | 24 / 7 |
| Ignoring wounds off | 280 (24.1%) | 21 / 3 |

**Method.** 1,200 six-empire games per arm with Sparta in every game, the other five seats random, the same seeds (720001 onward) and starts in each arm, stopped after turn 60 with `--safety-cap 60`. Exposed means the nearest rival starting capital, by hex distance, is Spartan; ties go to the lowest seat. The `--tape-out` tapes were replayed to read starts and eliminations. Only one rule was off at a time, so a combined effect is not ruled out.

**Who dies, and when.**

- Mongols 65% (60 of 92). Everyone else together 22% (238 of 1,068), from Egypt at 1% to India at 31%.
- By distance: 34% within 7 hexes, 25% at 8, 19% at 9 or 10, 2% beyond.
- The median elimination is turn 21, and three quarters come by turn 26. Most land before Walls can be finished.
- With Rome nearest instead, 9.3% (23 of 247). With any other faction nearest, 4.7%.
