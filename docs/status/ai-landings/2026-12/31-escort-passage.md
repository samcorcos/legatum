## Hard lets an escort cross a friendly troop (#4631)

A Settler and its Spearman both waited when a friendly troop stood halfway along their two-step route. The guard now sends both units to the destination if the escort can pay the whole crossing this turn. A troop ordered to hold reserves its own tile against other landings. An escort can still cross that tile. An incoming unit's reservation still blocks the route.

The regression test resolves the orders with the engine and checks where all three units finish, both with and without a hold order. Separate tests check an occupied destination, a reserved route and a crossing that costs too much. The movement rules are unchanged.

The guard recognizes the two orders a holding troop can receive, skip and upgrade. It can still wait unnecessarily behind a troop reserving its tile to fire or refit a siege weapon.

The full human benchmark passed on 45933ba980 against c261342dd7. Both builds stopped the proxy in all 16 games and held or won the same 128 of 224 checkpoints. The proxy survived in four games before and six after. Hybrid and storm counters stayed at 22.7% and 31.2%. This checks movement in a specific position and makes no claim about overall strength.
