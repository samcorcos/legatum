# Inca camp and pillage rewards pay Food (rules 144)

- A faction with no Gold silently zeroed every one-off Gold reward. Two had no replacement: clearing a camp (the card read "+0 Gold") and pillaging a Gold improvement (the button just said "Pillage Mine"). Ruins and natural wonders had already been converted to Science.
- Fix: one shared helper, `rules::gold_as_food_target`, pays the same amount as Food into the faction's city nearest the camp or tile. Preview and resolution share it, so the button and the outcome agree.
- When converting a no-Gold faction's reward, check the AI too: `military.rs::pillage_standing` keyed on `p.gold > 0`, so the Inca AI never pillaged Mines; it now also reads `p.food`.
- Tour `e2e/tour/inca-camp-food` builds an unguarded camp in a fixture (`barbarians.camps.push({ id, pos, founded_turn, guard: null, scout: null, next_spawn_turn })`) and plays the clear through the real engine.
