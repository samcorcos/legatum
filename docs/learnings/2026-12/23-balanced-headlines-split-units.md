# 2026-12-23: `text-wrap: balance` can split a number from its unit

Balancing the phone alarm headlines (#2789) cured a lone "VP" on the last line, but it moves every break to even out the
lines: "An unknown empire is 2 VP / from victory" became "is 2 / VP from victory" at 390 px, which plain wrapping had
kept whole. Balance needs non-breaking spaces inside "N VP" and "· AI N" (`WarPeacePlate.tsx::keepWhole`). Those make
the longest headlines wider, so at 320 px the headline is 28 px, not 30, to stay on two lines.

`phone-moments-dialogs.spec.ts` checks the breaks by reading each character's position in the live headline.
