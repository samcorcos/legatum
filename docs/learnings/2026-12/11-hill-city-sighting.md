# A hill city is invisible from two tiles out, so the assault never started

The siege march stages an army two tiles from a remembered enemy city, then sends one charging unit to buy a sighting so the next turn's assault planner (`city_assault.rs`, which only considers visible cities) has a real forecast. The sighting tile was any ring-2 tile, on the assumption that a unit sees two tiles. Line of sight (`los::blocker`) treats Hills and Forest as opaque to a viewer on lower ground, so when the city's ring is Hills (or Forest) no ring-2 tile sees the city. The sighting step then picked a ring-2 tile every turn, the city stayed unseen, and the whole army held (`SkipUnit`) until the campaign timed out.

Fix (`military.rs`, `Planner::sees_city_from`): the sighting tile must have a clear line to the city on the known map. A ring-2 tile with a clear line is still preferred; otherwise the unit steps beside the city, which always sees it (adjacent tiles never block). The same HP and exposure filters apply.

Combat lab (`--campaign-compare --campaign-ground hills,river --campaign-sizes 6,8,12 --campaign-screens 0,2,4`), ratio 2 or more on Hills: Hard's planner captures 14.9% -> 40.5% (0.72 -> 0.78 units lost per battle), player campaigns 33.0% -> 63.6% (1.29 -> 1.11 lost). River rows and the flat 576-cell default are identical. Storm still takes 88% on Hills, so the planner remains slower than walking in there; the remaining gap is a separate question.

Full games, first version: paired human gate PASS (neutral), but in a paired 6-player Hard census over 3,200 games Rome dropped in both 1,600-game batches (13.3% -> 11.6%, 11.1% -> 10.0%; pooled flips +24/-44, p = 0.02).

Cause of the Rome drop: `los::blocker` treats unknown terrain as opaque (right for player-view forecasts, which must not leak hidden tiles). For the sighting check that meant any unexplored tile between a ring-2 tile and the city rejected that tile, so the unit stepped beside the city and took its shot even on flat ground. The sighting check now counts unexplored tiles as open ground (walking there reveals them). With that, on master `5ca1621`: Rome-included paired benchmark, 1,440 games, 11.6% -> 12.0% (+31/-25, p = 0.50); 1,600-game random-roster census, every faction within noise (Rome 12.7% -> 12.9%); human gate PASS (no change); combat lab unchanged from the first version (Hills ai 14.9% -> 40.5%, campaign 33.0% -> 63.6%).

Gotcha: a geometry helper written for player-view forecasts (`los::visible`, unknown = wall) gives the opposite of what a planner wants when it asks "would I see it if I went there"; pass known terrain or an optimistic default.

Gotcha: when the lab reports `city_visible: false` for the `ai` policy, check `PlayerView` city visibility before suspecting the forecast. Here the assault planner never ran at all.
