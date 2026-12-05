# Hard buying strategic tiles with Gold does not win more games

Hard never buys tiles, while human seats often buy a border tile to bring a strategic deposit inside their borders. A tile-buying pass for Hard was built and measured (code kept on branch `claude/project-thread-jskjq5`, commit `5cba9ec`, reverted in the same PR): genes `buy_tiles` (payback turns: a tile with a known strategic deposit is bought when `supply_value::own_gain`, or two users of the era's resource when none is spare, at 2 Gold per Production over that many turns covers the price), `buy_tiles_reserve` and `buy_tiles_first`.

- **With the full Gold reserve it never fires.** Hard nets about 5 to 7 Gold a turn in the mid-game and its treasury sits below its ordinary reserve (the price of a defender, 250 Gold and up), so a 75-Gold Iron tile is never affordable.
- **Letting tiles spend that reserve costs wins.** One-vs-five duel ladder (`rush_ladder --mode duel`, seeds 7001-7600, one seat with the gene against five Hard seats, paired): payback 10 turns, 1.2 tiles a game, win rate -2.3 points (95% interval ±2.6); payback 20, 1.6 tiles, -1.7 (±2.9); payback 40, 1.8 tiles, -2.5 (±2.9). VP share and city counts flat. The Gold went to tiles instead of the emergency defenders it was being kept for.
- **Peace-only buying is flat.** Spending the reserve only while at War with nobody fires in a third of games (0.5 tiles a game): +0.3 points (±2.2).

Do not retry tile buying as a way to make Hard stronger unless Hard's income changes a lot: its Gold is worth more as defenders. Base arm reproduced exactly across two runs (17.7% win, same seeds), so the ladder is deterministic and paired.
