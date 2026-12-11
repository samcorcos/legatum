# AI resource leases were priced at a quarter of what the supply is worth

The AI priced a 30-turn strategic resource lease at 12 Gold per Production a turn of unmet demand
(`crates/ai/src/deals.rs`, `RESOURCE_BUY_GOLD_PER_PPT`), and asked 20 per Production a turn, or a
30 Gold floor, to sell. An idle Forge (+3 Production a turn) or University (+4 Science, priced as 4)
was therefore bid at 36-48 Gold, which `plan_trade_offers` turns into "1 Gold a turn for 30 turns".
Those 30 turns of the building are worth 90-120 Production; at the tile score's exchange rate
(Production 3 : Gold 2, so 1.5 Gold per Production) that is 135-180 Gold, and buying the
Production outright costs 2 Gold each.

Real uploads (209 games with deals on, 2026-12-06 to 12-10, responses matched to offers by
proposal id from the order tapes, so counts are approximate): AI-to-human lease buy offers were
almost all 1 Gold a turn or 24-48 Gold; humans accepted about 1 in 10 and ignored or declined the
rest. AI-to-AI buy offers at the same prices were accepted about 1 in 20.

Fix: bid 40 and ask 50 Gold per Production a turn (one Production a turn for the lease is 45 Gold
at the tile-score rate, so the bid sits just under fair value and the ask just over), ask floor 50,
per-unit bid cap 240 (a Research Lab's 6), ally discount 85% so the ally ask and floor (42) stay
above the bid. An idle Iron user is now bid at 160 Gold or 5 Gold a turn. Simulations and the recorded-game
gate run with deals off, so they cannot see this change; poorer AIs now make fewer buy offers
because the fair price exceeds a quarter of their free Gold or Gold a turn.
