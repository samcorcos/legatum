# Scholars bring knowledge along the trade roads of the 3D map

*Superseded for the 3D model by [`02-3d-one-caravan-model.md`](02-3d-one-caravan-model.md) (#5353, Sam, 2027-01-01): technology diffusion now uses the standard era caravan model in every era instead of a separate donkey-cart scholar pack. The privacy rules and tile-card hover line remain.*

2027-01-01, #4757. Sam, 2026-12-31: "we may even want some visual, kind of like we have for caravans, to show that technology is moving from one country to another, maybe capital to capital or something."

**Decision (the lead).** While another empire's knowledge makes your current research cheaper, a scholar with a donkey cart of papyrus rolls travels a trade road from its capital to yours, as far as you know them. He is a picture only. He can't be selected, attacked or stopped, and he changes no rule.

- One cart for each empire that gives the discount, and never two at once from the same one. Without a discount or an open road nobody comes.
- The engine names the empires and the percentage, from the same calculation as the price (`economy::tech_teachers`, `economy::diffusion_percent`). The picture can't disagree with the number.
- His road is chosen only from what you know: the cities, roads, land and units you have seen. So it can differ from the road that really gives the discount. Chosen from the true map, the road that lights up would tell where an unseen capital or a hidden army is.
- He leaves from the capital if you know it and it is on an open road you know. Otherwise he leaves from the nearest city of that empire that is. If you know none, nobody comes, and Research still shows the discount.
- The land and the armies of an empire you haven't met count as closed to him, because you aren't told whom it is at War with.
- He shows only on land in sight. Nobody sees what another empire researches, and whoever only watches a game sees no scholars.
- When more or less of his road comes in sight, he goes on where he is. When his road closes he is gone at once, and the next one takes the new road.
- From a town under attack he turns back like the traders (`2026-12/31-3d-caravans-keep-away-from-fights.md`), by the same code, and none sets off while it lasts. An army that stands on his road closes it, and then he is gone at once.
- A cloth in the sending empire's colour covers the front of the cart, and the pale rolls show at the open back.
- Pointing at a hex on his road says what he brings: "Knowledge of Writing from the Mongols: 20% cheaper." Where several empires give the discount but not all their roads cross that hex, the line gives the total they make together.
- He walks a little slower than the horses. They leave the town later instead of queueing behind him. The next of them keeps 8 seconds, or its usual interval where that is shorter, behind one that was held up, because two in a bunch ran into each other when they turned back.
- He uses the gateways, the size and the frame rate of the caravans.

**Limits for now.** There is one look, for an early age. An empire from the Machine Age on, whose goods go by lorry, sends nobody until later ages have their own look. The scholars follow the research the turn began with. A technology chosen during the turn shows from the next one.

**Tried and rejected:**

- The scholar alone on foot. At normal zoom he was a speck.
- The scholar riding a donkey between two baskets of rolls. He looked too much like the packhorse that carries Food.
- A mark with a scroll beside the capital's name plate. The lead dropped it.
