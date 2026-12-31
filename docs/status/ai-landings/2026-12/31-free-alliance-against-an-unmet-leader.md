**The AI prices an Alliance as free when the partner fights an unmet empire close to winning (#4775, 2026-12-31, on at every level, no new parameters).**

An Alliance costs no upkeep while either side is at War with an empire close to winning. When the AI had not met that empire, its view lost the War and the free price with it, so it could refuse a free Alliance because it could not afford the upkeep. The engine now tells it that the Alliance is free, without naming the enemy, wherever a player would be shown the price. The Inca, who are shown no price, are told nothing.

Search still charges the ordinary upkeep inside the games it samples, because they do not contain the partner's War. In a test position it accepts the free offer anyway, with the scripted, fast, live and in-app settings.

The full paired human benchmark passed against 5fbd47182c. Both versions stopped the proxy in 16 of 16 games and held or won 128 of 224 checkpoints, and every recorded-game metric was equal. The raw results differ only in timings, so no recorded position reaches this case. The run shows no regression and no gain in strength. The evidence for the fix is the unit tests. Balance simulations are paused, so none were run.
