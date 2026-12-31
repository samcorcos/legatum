# The world market (#4202)

Any strategic resource or good can be bought or sold for Gold at the end of the turn (`market`), at a price that only trades move. `Order::MarketBuy`, `Order::MarketSell` and `Order::SetSellAbove` are new. A game that gives none of them plays as before. Save shape gains `GameState::market` and `Player::sell_above`, each omitted when empty.
