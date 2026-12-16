# 2026-12-16 · Say "+N VP available", not cards ready (#2107)

The top bar's chip, the end-turn check and the advisor say "+N VP available" and count only VP that score when this
turn resolves: the one Age card you would pay (one a turn) when it scores now, plus a one-time faction act that scores
at once (the New Fire; Scorched Earth and Share the Learning only once their VP would win, the window the turn offer and
the Hard AI use). A Treatise or Food Tribute the stores cannot cover yet, or a card the advisor says to hold while
exposed, is left out. One picker (`pointsAvailable.ts::recommendedCard`) chooses the Age card for the chip, the end-turn
check, the advisor's text and ring, and the Age cards panel's face-up card.

Why: in a Russia playtest the player missed Scorched Earth's 2 VP because nothing said points were waiting ("you just
somehow didn't even realize that you have points available"). A count of cards ready hid the faction act and promised
points a slow Treatise would take about 19 turns to deliver; surfaces that each picked their own card contradicted each
other.
