# A barbarian camp appears every 6 turns, with no limit on their number

From turn 10, one new camp appears in the fog every 6 turns, at least 6 hexes from every city and every other camp (#5302, `barbarians::spawn_camps`). It was every 12 turns, up to one camp per 120 land tiles and one per two empires, with a third of them at once on turn 10. If no tile fits, none appears and the next try is 6 turns later. Rome's frontier camps and the overseas camps are unchanged. The save shape does not change.
