# 3D city walls are modelled to scale, not slimmed paintings (2026-12-23)

**Decision (lead, under the user's instruction that walls must be to scale).** On the 3D map the town stays the user's
painting on 3D shapes. The wall around it is a modelled ring, sized from that town's own storeys.

**Why.** Two versions were compared at the same spot and zoom. The painted wall squeezed to scale read as the scalloped rim
of a plate, because its towers and battlements were drawn for a wall four storeys tall. The modelled ring reads as masonry.

**Scale.** A wall follows the storeys its town painting shows: about two storeys round a Machine Age metropolis, about one
round an Ancient town, whose painted wall was already that low and only its towers were oversized.

**Cost.** One ring per wall style and town scale. Issue #2353. See `23-3d-cities-use-the-paintings.md`.

**Medieval cities.** Their paintings carry a wall of their own: see `23-3d-medieval-cities-use-the-metropolis-paintings.md`.

**Replaced in part (2026-12-24)** by `24-3d-map-is-a-tabletop.md`: towns are solid models. Walls stay to scale.
