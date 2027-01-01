# Scholars bring knowledge along the trade roads of the 3D map

2027-01-01, #4757. Sam, 2026-12-31: "we may even want some visual, kind of like we have for caravans, to show that technology is moving from one country to another, maybe capital to capital or something."

**Decision (the lead).** While another empire's knowledge makes your current research cheaper, a scholar with a donkey cart of papyrus rolls travels the trade road from its capital to yours. He is a picture only. He can't be selected, attacked or stopped, and he changes no rule.

- One cart for each empire that gives the discount, and never two at once from the same one. Without a discount or an open road nobody comes.
- The engine names the empires, the road and the percentage, from the same calculation as the price (`economy::tech_teachers`, `economy::diffusion_percent`). The picture can't disagree with the number.
- He shows only on land in sight. Nobody sees what another empire researches.
- Where a capital has no part in the open road, he leaves from or goes to the nearest city that has.
- A cloth in the sending empire's colour covers the front of the cart, and the pale rolls show at the open back.
- Pointing at a hex on his road says what he brings: "Knowledge of Writing from the Mongols: 10% cheaper." Where several empires give the discount but not all their roads cross that hex, the line gives the total they make together.
- He walks a little slower than the horses. They leave the town later instead of queueing behind him.
- He uses the gateways, the size and the frame rate of the caravans.

**Limits for now.** There is one look, for an early age. An empire from the Machine Age on, whose goods go by lorry, sends nobody until later ages have their own look. The scholars follow the research the turn began with. A technology chosen during the turn shows from the next one.

**Tried and rejected:**

- The scholar alone on foot. At normal zoom he was a speck.
- The scholar riding a donkey between two baskets of rolls. He looked too much like the packhorse that carries Food.
- A mark with a scroll beside the capital's name plate. The lead dropped it.
