**A begun world wonder stays on its tile (`production.rs::wonder_tile_rank`, #5239, 2027-01-01, at every level, no new parameters).**

Production for a wonder is kept separately for each tile. The AI chose the tile again every turn by `wonder_tile_penalty` alone, so a rival's unit or border moving could send a half-built wonder to another tile, where it started from nothing. Now the legal tile with the most Production for that wonder comes first, whether it is being built or banked; the penalty decides only between tiles with equal work. Unassigned Production counts for no tile. The mission's wonder, routine production, the Swiss wonder purchases and the Yam Relay Station all use this order.

Evidence: two uploaded games. Khanbaliq had 179 Production spread over three Grand Canals, and Tenochtitlan left 95 behind to start again next door. Unit tests cover each choice. No simulations were run, so we claim no gain in strength.
