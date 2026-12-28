# A 3D bridge shows by its dark deck, not by its pale walls (2026-12-28)

In the real page the bridges of #3550 stood in the right places and could hardly be found at normal zoom (1.25). They were
judged before the roads were given their own colour under a country's tint (#3594). Since then a road is as pale as the paved deck was, so a
crossing looked like more road with two thin grey lines.

- The deck is now paved in stone darker than any road, between pale walls. Its ends still take the land's own colour.
- Only the pack's picture changed (`tools/art/bridge/build.py`). The shape, and so `OVER` in `bridges.rs`, stayed.
- None of the checked-in saves has a river: they are older than rivers. To see bridges in the page, play a new game with
  `Game.standard_setup` and `end_turn('{}')`, all seats AI. Before giving a seat to a person in the save, drop `archive` and
  `history`, or loading fails with "saved archive does not match game state".
- Judge a bridge again whenever the roads change colour.
