# Industry in every new game

> Blitz was removed on 2026-12-29 ([decision](29-remove-blitz.md)). What this says about Blitz is history; the rest still applies.

Sam chose Industry as the default on December 29 (#3930). This supersedes the [opt-in decision](26-industry-beta-direction.md). Players no longer need to find an advanced setting to get the manufacturing chains and their technology tree.

Solo games, AI spectators, Blitz and online rooms use Industry. Provinces remains optional in Standard games. The simulator follows the game unless given `--no-industry` for comparisons. Saves and tapes keep the rules recorded when the game began. Removing those older rules is separate work (#3932).
