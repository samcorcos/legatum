**India's Revenue Office counts the corruption it halves (#4600, 2026-12-31, India at every level).**

A Revenue Office gives 3 Gold and halves corruption in its own city (#4587). The AI scored it as a plain Market plus its value toward the Imperial Diwan, so a far city that would get back Food, Gold, Science and Production ranked it no higher than a city beside the capital.

The AI now takes the city's yields with the Office built, as the engine quotes them, less its yields now. Whatever they are worth beyond the 3 Gold of a plain Market is added at the rate the Market score already uses (`crates/ai/src/production.rs::halved_corruption_value`). There is no new tuning value, and the AI has no copy of the corruption formula. A city within 4 tiles of the capital has no corruption and keeps its score. The AI's view now carries the engine's after-building yields for this Office, as it did for the Forge and Factory (`crates/core/src/research.rs`).

Cities a human hands to the automation already counted it, because their view quotes every building (`economic_automation.rs`). No win rates were measured.
