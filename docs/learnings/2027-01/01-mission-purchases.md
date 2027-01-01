# Mission orders and city purchases

The engine reads city orders in sequence. A mission must precede its wonder, and the city's production order must precede its purchase. Otherwise the engine can reject a wonder whose mission has yet to start or a queued building that the city just bought.

Keep purchases in their original order when inserting a mission. Even two purchases that both succeed can give different unit numbers if reversed. Compare resolved turns as well as order lists (#5125).
