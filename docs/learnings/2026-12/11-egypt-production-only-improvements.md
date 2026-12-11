# Egypt was offered improvements that gave it nothing

Egypt (the Nile) has no Production, and the city view already hid the Quarry for that reason, but
the bare-Hill Mine and the Lumber Mill (both +1 Production only) were still offered as build cards.
Building one gave an Egyptian city nothing. The tech cards had already dropped those lines for Egypt
(`CardEffect::Production`), so only the build list leaked. One shared test now decides it:
`improvements::production_only` (Quarry, or a terrain improvement whose only yield is Production),
used by `view.rs::city_detail`. A Mine on a known Copper, Iron or Coal deposit stays offered.

The Hard AI already valued these at 0 on the Nile (`production.rs::improvement_value`); Easy and
Normal Egypt used to build them, so their sims may shift slightly. No `RULES_VERSION` change: the
orders stay legal, only the offer is gone.

When a faction loses a yield, check every surface that offers something paying only that yield:
build list, tech cards, tile previews and the AI's valuation.
