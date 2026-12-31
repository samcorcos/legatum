# 3D units stand where the painted tokens stand (2026-12-23)

**Decision (units lane, asked for by the lead).** On the 3D map every unit keeps the place, size and order of its painted
token. A garrison stands in front of its town at full size, walled or not. A town's nameplate stays put and fades over a
unit under it. No unit changes between 3D and painted while it moves or fights.
At rest each unit also takes the pose and the facing of its painting, and its owner's badge sits at the upper left.

**Why.** A selected gun in a town was almost hidden behind roofs, and nameplates moved up to 60 pixels to clear the figures.
The two maps should read the same way, and the player's unit must never be hidden.

**Cost.** A garrison covers part of its town, as on the painted map. Issue #2818.

**Replaced in part (2026-12-24)** by `24-3d-map-is-a-tabletop.md`: solid units have their own size, pose and facing. The player's
unit must still never be hidden.

**The resting pose is replaced (2026-12-31)** by `31-3d-units-rest-naturally.md`: units stand naturally at rest, and the painting's pose
belongs to the attack.
