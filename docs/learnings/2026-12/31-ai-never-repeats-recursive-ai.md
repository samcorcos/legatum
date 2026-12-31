## 2026-12-31: In 40 Hard games the AI never repeated Recursive AI, because of its safety check

- **Finding.** We expected AI empires to skip researching Recursive AI again because the market never counted the 20 Microchips they want for it (#4572). A change that counted them was written and reviewed, then dropped, because it would not have altered a single order in the games we measured. The safety check in `crates/ai/src/research.rs::repeat_pays` stops the repeat first.
- **Evidence.** 40 six-player Hard games on `007e4698af` (seeds from 91000, average 278 turns). On each turn where an empire knew every technology, a temporary log recorded what blocked the repeat and which Microchip order the AI would place with and without the change. 77 empires reached that point.

  | Turns with every technology known | Count |
  | --- | ---: |
  | All | 2,653 |
  | A repeat would earn back its cost by turn 300 | 609 (40 empires) |
  | "Urgent" was on | 2,649 |
  | The safety check allowed a repeat | 0 |
  | Repeats started | 0 |
  | Microchip orders the change would alter | 0 |

- **Cause.** `research_signals` sets "urgent" for a direct threat, an exposed border city, a hostile neighbour in reach or a neighbour in a later era. By the time an empire knows every technology, one of these was nearly always true. War blocked the other four turns.
- **What remains unknown.** On 183 of the 609 turns (21 empires), "urgent" was the only safety concern, and there was no direct threat. The empire held at least 20 Microchips on 116 of those turns. We did not test how often relaxing the safety check alone would lead to a repeat.
- **Decision.** Leave it as it is. A repeat adds 10% Production late in the game, nothing shows that it helps the AI win, and we did not measure that. Reopen #4572 if a recorded game shows an AI losing because it never repeats Recursive AI.
- **Next time.** Before pricing something the AI doesn't do, log the conditions on real Hard turns and count how often each one blocks it. Unit tests passed here because they set up a calm empire, which these games never had at that stage.
