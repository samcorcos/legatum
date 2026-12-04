# A deal price must cover every term on the table (2026-12-04)

The AI's "What would it take?" quote priced only lump Gold. Once an offer could also carry Gold a turn, the quoted price was wrong for any offer that had both: an offer at the quoted price could be refused, or the player overpaid. A price is only exact when the quote takes every term the offer carries. `suggest_deal_gold` now takes the offer's Gold a turn and searches the lump Gold with it in place. The AI counts 1 Gold a turn as 8 lump Gold (`gpt_lump_equivalent`).

Two things to keep in mind:

- The AI never pays back for a treaty it only tolerates. With 1 Gold a turn on the table, an Open Borders price of 1 Gold drops to 0, not below. Test quotes against the AI's rules, not against arithmetic.
- Adding a term to an online query needs a new `welcome` flag (`deal_quote_gpt`) as well as the field. An older host ignores the unknown field and would answer for an offer without that term, which looks right and is wrong. The client sends the term only when the host says it understands it, and says so in place otherwise.

When a deal gains a new kind of term (cities, resources), extend the quote in the same change, or the live answer becomes a guess again.
