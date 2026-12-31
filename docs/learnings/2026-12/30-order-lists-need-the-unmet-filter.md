# A second list of orders needs the unmet filter too (2026-12-30, #4136)

`view::unmet::hide_unmet` refuses a War on an empire the AI has not met by changing `diplomacy.actions`. `diplomacy.units_inside` lists orders as well, so after a merge with no text conflict it still named that War, and `leave_first::as_if_outside` opened it again. The list also showed which empire the unmet one is allied with. `hide_unmet` now drops those entries. A new view field that names an order or a team must be handled in `hide_unmet`.

The forecast (`new_wars`) is empty for the coalition's target when we have not met it. Code that needs to know whose land a unit must leave has to read the tile's owner as well.
