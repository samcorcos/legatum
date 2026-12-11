# Advisor card: keeping the units a tip names in view (2026-12-11, issue 1448)

At 1000x600 the early-war card often has no place that leaves the threatened city, the enemy army it describes and the side panels (race ribbon, Share the Learning, This Turn) all visible: the right edge is taken by panels, so the card falls back to the left edge, right over an army placed west of the city. Adding the units as keep-clear rects alone changed nothing in that scene, because no edge or height clears them.

What works: the tip lists the units it names (`Suggestion.keepClear`); placement tries to clear them like your own cities, and when the card still ends up at an edge over them it moves the camera once per card (`map/camera.ts::centerOnWorld`, a smooth glide) by just enough to put them beside the card. Once per card id, so the player keeps the camera afterwards. On a larger window (1440x900) the usual slot already clears them and nothing moves.

Limit: the own-city keep-clear rect is narrower than a long city banner, so after the nudge a banner's right end can sit under a card that moved to the right edge on a later step.
