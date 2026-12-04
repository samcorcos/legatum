# Smoke over a city means damage, nothing else

Ambient chimney smoke over healthy towns of city size and up (`idleLife.ts::drawChimneySmoke`) used the same engraved
cloud as a damaged city's smoulder (`smoulder.ts`, shown below 98% health). Players took a peaceful town's chimneys for
leftover battle damage after a war ended. Removed in #796: one visual sign carries one meaning, so smoke rising from a
city is now a damage signal only. Idle life keeps the water glints. When adding ambient map life, check that it does
not reuse a sprite or effect that already signals game state.
