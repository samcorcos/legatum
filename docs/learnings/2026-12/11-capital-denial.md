## A capital can break a hold even when its captor scores nothing

At turn 324 of seed 9311003, Rome held 10/10 VP including Sparta. Five ranged attacks left Sparta at zero health and advanced Rome's count from five to six. Adding the Swiss move into the city put Rome at 9 and broke the hold. The Swiss earned one point. Both outcomes reproduced on a rules 138 test position reconstructed from the rules 137 board.

The Hard advisor already chose the capture in this position. The planner's estimate of the loss to Rome was still zero. Test the estimate separately from the chosen order. A capital can be attractive for other reasons, and retaking your own or a teammate's capital removes the rival's point without awarding one to you.

Use the current holder's scored CapitalTaken entry for denial. Keep the captor's gain separate. A CapitalSacked entry stays with its scorer. Regressions in crates/ai/src/hold_tests.rs and app/src/ui/ObjectiveSheet.test.tsx cover the distinction and the extra loss needed when a team is above its target.
