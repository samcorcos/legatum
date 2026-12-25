# A retaken capital can score its captor nothing (2026-12-24)

- The point for a rival's original capital goes to a holder from another team than its founder (`scoring.rs::capitals_held`). The founder, or a teammate, who takes the city back scores nothing, and a world wonder in it scores only for its builder. Yet a rival who takes your own original capital, wonder and all, does score. So a card about either point says what you lose, never what the captor gains (`ownHeldWith` in `vpCards.ts`, `own_held_with` in `points.rs`).
