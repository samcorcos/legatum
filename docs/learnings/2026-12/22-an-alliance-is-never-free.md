# An Alliance is never "Free" (2026-12-22)

Quick deals and the empire page called an Alliance "Free" when the rival asked for no Gold, although each ally then pays upkeep every turn for its own cities. A price now counts what an agreement costs to keep: with no Gold either way the upkeep is the price ("−3 Gold a turn"), and beside a Gold price it is a red note that says who pays ("You pay 3 Gold a turn"). The figure is core's `DiplomaticAction.upkeep`; `TradeRow.upkeep` in `app/src/quickTrade.ts` carries it, and is empty for an empire that uses no Gold.

The native iPhone empire page matches it (#2389): `crates/native/src/rivals.rs::offer_row` prices an Alliance that asks no Gold by its upkeep, and `OfferRow.upkeep` is the red line beside a Gold price.
