# A refund of nothing is a different sentence, not a zero (2026-12-26)

An Inca city that lost a wonder race read "You got 0 Gold back, half the 120 Production ...": the engine gives the Inca
no Gold, and the line only filled in the figures. The same line said "Production" to Egypt, which builds with Food.

- The words are in `app/src/wonderRace.ts` (`wonderLostRefund`) and `crates/client/src/report/mod.rs`
  (`wonder_lost_refund`), which the iPhone's card now uses too. Change both together.
- The web-against-Rust report test always sent a refund of 620 Gold, so it could never see the zero. It now sends both.
- For any line about building, ask what Egypt (`costYield`) and the Inca (no Gold) read.
