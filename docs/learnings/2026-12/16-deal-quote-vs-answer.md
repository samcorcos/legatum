# A deal quote is exact for this turn, not for the turn the AI answers (issue 2100)

**2026-12-16.** A human Russia playtest (upload `web-1797448671383-35635d95ef21d000-f07576dd9b52b800`) saw the deal table say Sparta "accepts these terms" for a Peace in which Sparta paid 47 Gold, then Sparta refused, and three turns later accepted 35 Gold.

Replaying the tape with Sparta's own brain re-run every turn (a throwaway `peace_probe` example on engine 8dc787423; the brain's diplomacy orders matched the tape) showed:

| Turn | Sparta's Gold | Quote for a Peace Russia proposes | What happened |
| --- | --- | --- | --- |
| 122 | 230 | Sparta pays up to 47 | Russia proposed 47; Sparta bought a Spearman for 144 Gold the same turn |
| 123 | 100 | refused | Sparta refused proposal 63 (47 Gold) |
| 125 | 142 | pays up to 35 | Russia proposed 35 |
| 126 | 163 | — | Sparta accepted proposal 65 (35 Gold) |

The quote (`ai::deals::suggest_deal_gold_with_resources`) runs the same scoring the AI uses to answer, on the AI's view of the current turn; it did not reflect the 144 Gold purchase Sparta ordered that same turn (the quote after Sparta planned its turn was still 47). The answer comes from the AI's view on a later turn, after its own spending and that turn's battles. A Peace the AI pays for is capped at a share of its free Gold (`truce_cap`), so asking for the full quoted amount is the most fragile offer there is. There is no randomness for Hard (`order_lapses` only drops answers on easier levels).

Fix (UI only, no rules or AI change): the verdict says "would accept these terms now", and the Guide says an AI answers from what it holds on the turn it answers, so battles and spending in between can change its answer. A truer forecast would need the AI to price against its Gold after this turn's planned purchases, an AI change that needs benchmarks.
