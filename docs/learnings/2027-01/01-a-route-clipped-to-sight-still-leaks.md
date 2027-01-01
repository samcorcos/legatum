# A route clipped to what a player sees can still tell what they don't

2027-01-01, #4757. The scholars' roads were chosen on the true map and then cut to the land in sight. Every hex sent was visible, so the privacy test passed. But which visible road lit up depended on where an unseen capital lay, and on whether a hidden army closed another road.

Cutting the result is not enough. Make the choice itself from what the player knows, here `view.rs`'s own city list and `CommercialSight::with_visible`. Test it with two worlds that differ only in hidden facts and must give the same answer (`a_scholars_road_tells_nothing_hidden`).
