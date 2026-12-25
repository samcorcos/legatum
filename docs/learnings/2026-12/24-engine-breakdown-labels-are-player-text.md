# Engine breakdown labels are player text, and the copy checks don't see most of them

2026-12-24. The Settle card's Details said "15 × 2 hexes beyond 6" and "Corruption: 6 hexes from the capital (-20%)" while the
rest of the game says "tiles" and uses a true minus (−). These labels come from the engine (`settlement.rs`, `economy.rs`,
`research.rs`) and are shown as they are. The copy audit (`app/src/test/playerText.tsx`) reads only one of them, the
Corruption line of a city, and the glossary check that would catch "hexes" runs only over that text, never over the Settle
card's Details (`copySource.test.ts` reads Rust strings, but only for the `source: true` phrase rules). When you add a breakdown
label in Rust, write it as player text: tiles, "1 turn" but "2 turns", and − for a loss.
