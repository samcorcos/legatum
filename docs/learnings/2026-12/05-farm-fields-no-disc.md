# Farms read from their fields alone

A standing Farm no longer draws its painted disc (`improvementArt.ts::fieldsOnly`); the farm ground baked into the terrain cache carries it, with a fuller core and higher opacity than the pasture ground (`terrain.ts::improvementGroundLook`). Neighbouring farms merge into one field pattern, which reads better than a row of separate discs. A pillaged Farm keeps the disc, because pillaging clears the ground code and the scorch mark needs something under it.

Screenshot gotcha: right after a camera jump, map chunks repaint progressively and show soft low-resolution edges for a few seconds. Wait about 7 seconds before capturing a map shot for review, or the blur looks like an art fault.
