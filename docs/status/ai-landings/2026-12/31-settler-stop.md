## Hard forecasts where a Settler and escort will stop (#4559)

Hard uses the engine's turn-start movement allowance and the cost of each step on the chosen route. It checks the escort on the same terms. If a friendly troop or reserved tile is in the way, the escort can try another path. The shared forecast also checks arrivals at garrisons and occupied cities. This changes no movement rules.

In Hard seed 7101 through turn 179 on ab529a7783, the old calculation matched 42 of 52 escorted Settler stops. The new calculation matched all 52 on those same orders. In the changed game it matched all 57 escorted stops. Two of 25 unescorted predictions still missed. The forecast cannot guarantee that the engine will take the same route or that the way will stay clear. These are movement checks in one game, not a strength estimate.

The full human benchmark passed on d0edb442af against ab529a7783. Both builds stopped the proxy in all 16 games and held or won 128 of 224 checkpoints. Hybrid counters went from 23.0% to 22.7% and storm from 30.9% to 31.2%. Both intervals include zero.
