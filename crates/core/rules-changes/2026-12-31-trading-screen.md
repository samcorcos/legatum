# Trading screen

At the world market buyers pay 115% of the middle price and sellers get 85% (were 150% and 75%): `market::BUY_PERCENT`, `SELL_PERCENT`.

`Order::SetStandingBuy { kind, rule }` keeps at least `keep` of a material while it costs at most `price` Gold each (`market::standing_purchase`, `Player::buy_rules`). It is paid after the turn's orders (`market::trade`), and leaves promised Gold and `market::upkeep_reserve`. A standing sale never sells what it keeps.

`GameState::market_trades` holds the trades of the last 20 turns. Every empire reads them in `MarketView::news`, without the name of an empire it has not met.

`Event::MarketBought` has `standing`. `StockPlan` has `trades` in place of `sales`, and `gold` (`market::GoldPlan`).
