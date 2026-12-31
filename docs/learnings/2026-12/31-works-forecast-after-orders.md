## 2026-12-31: the works forecast must start from what the orders leave (#4673)

The app had its own copy of the works rule (Forge, Factory and so on) to update a material's "+N a turn" when the player changed what their buildings leave. It started from the stock at the start of the turn, so it missed everything that leaves the stock before the works run: market sales, purchases, new builds and offers. With 10 Iron, a Forge and a sale of all 10, it showed +3 Iron and +1 Steel. The turn gave +4 Iron and no Steel.

The fix passed the engine the state the orders leave. Later the same day works stopped using up materials (#4641), so no order changes what they make, and the code went away. The app shows the engine's figure as it is.

When a forecast depends on something that happens at the end of the turn, pass the engine the state just before that step instead of repeating the step in TypeScript. Test it against a turn that was actually played (`WorldMarket.wasm.test.tsx`).
