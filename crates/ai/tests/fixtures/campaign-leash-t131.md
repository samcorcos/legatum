# Player campaign leash regression

`campaign-leash-t131.json.gz` is the complete `GameState` before turn 131 of a recorded
browser game (rules 139, web build `0fab291`), rebuilt by replaying the game's tape from its
initial state; every recorded hash matched. Its hash under rules 139 is `9604692516629291206`.
Seat 0 (Byzantium) launches a campaign on turn 131 with three Riflemen (units 198, 209, 236)
against Allahabad (city 31, India, Walls V) at (6,23); the Riflemen stand 1, 2 and 1 tiles away.

Before the fix, `ScriptedBrain::campaign_plan` sent 236 into the city but moved 198 to (9,19)
and 209 to (8,19), 4 tiles back: Hard's `press_strike` pass had picked them for a strike on
another target, and the campaign leash allowed any move ending within 4 tiles of the city.
In the game the city held that turn and the two Riflemen walked away from it.

The test checks that no member's move ends farther from the city than it stands and that all
three members go at the city.
