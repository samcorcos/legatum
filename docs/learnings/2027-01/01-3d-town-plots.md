# Test town growth on one tile through both packs

Date: 2027-01-01 (`crates/render/src/board/plan/classical.rs`, #4454)

Classical towns switch packs at population eight. Each pack has its own house sizes and model numbers. Sorting the same candidate sites by distance gives different streets if a larger house in the second pack rules out the next site.

At a change of pack, compare the footprint and height of the houses actually placed on the same tiles. Within the city pack, compare the entire placement as the city grows. Run that check on dry ground, beside coasts and rivers, with and without Walls and with roads from each direction. A picture of each size on a different tile cannot show which houses moved.

A similar problem affects landmarks. A site that fits at population thirteen may be outside the Walls at eight. Reserve the plots before building the first street. Check the buildings against both rings and every possible road before filling the outer streets. A wall pulled inland by water can lie closer to the centre at the next size. Check the actual mesh at both distances, including any tree behind a house that reaches past its lot. Check the actual places a pair of units and their aircraft occupy as well. A check against a single unit in the middle misses the aircraft behind the pair.
