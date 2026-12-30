## 2026-12-30: How a player could profit from an AI that trades at market prices

- **Buy first, then sell to the AI.** An AI that pays today's market price in a direct deal can be charged for a price rise the seller caused: buy 10, the price rises, sell 10 to the AI for more than they cost. The same works in reverse with a sale. The AI therefore prices a direct deal at what the last units moved for, counting its own unused purchases and its recent sales as if they had moved the market (`crates/ai/src/market.rs::most_to_pay`, `least_to_take`).
- **Trade around a large AI order.** Buyers pay 120% and sellers get 80%, so buying before the AI and selling after it pays once the AI buys more than 35 units (the price rises by half, 2^(35/60)). The AI holds at most 30 unused imports of a material.
- These bounds hold while the AI uses nothing. A price that real use raises over many turns can still be bought early and sold late. That is ordinary speculation, and the design allows it.
- `PlayerView` has no market events, so the AI reads how much of an order was filled from its stock: held now, less held before, less income, plus sales.
