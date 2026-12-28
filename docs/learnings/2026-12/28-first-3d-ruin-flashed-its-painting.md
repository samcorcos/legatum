# The first 3D ruin flashed its 2D painting (2026-12-28)

The page paints a site in 2D for as long as its solid piece is not here. The board asked for the pack `works` only once the
seat knew a land work, camp or ruin, so the first one found showed its painting until 3 MB had come. `packs_wanted` now names
`works` with the first land, as it does the trees.

A test that installs all wanted packs after sending the sites cannot see this. `the_first_ruin_found_stands_solid_at_once`
installs them before. The pack `wonders` is still asked for only once a natural wonder is known.

Asking early is not enough on a slow line: the first picture waits at most four seconds for the pack, and a ruin found after
that was painted until it came. The page now draws nothing for a ruin while `works` is on its way (`ruinsOnTheirWay`). It
paints the ruin again when the pack fails, also while it is asked for again, or after 20 seconds. Camps are still painted meanwhile, because a hidden camp is
a hidden danger.
