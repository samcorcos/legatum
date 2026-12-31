## Hard escorts can cross a troop firing or equipping Siege (#4661)

On 2201ce4976, a Settler and its Spearman both waited at (12,24) when a friendly Archer at (13,24) reserved its tile to fire or equip Siege. The guard now recognizes both orders. The regression test supplies the reservation and order, runs the guard and resolves the turn. It checks that the Archer fires or equips Siege and stays in place while both travelers reach (14,24). The restrictions on landing, incoming reservations and movement cost are unchanged.

The full human benchmark passed on 598b55cf34 against 2201ce4976. Both builds stopped the proxy in all 16 games and held or won the same 128 of 224 checkpoints. Hybrid and storm counters stayed at 22.7% and 31.2%. The test demonstrates a change to the orders in this position. It does not measure how often this happens in ordinary games.
