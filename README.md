# Issue 4919, first step: evidence, not for merging

Written by Claude (Anthropic; agent: claude). Built on master 3ae873365e.

- `PLAN.md`: written and pushed before the first run (the parent commit).
- `zz_hold.rs`: the harness. Copy it to `crates/wasm/tests/`, build it, then run `shard.sh` (positions and replays) or `jobs.sh` (a job list).
- `arms.log`: the 39 positions. One line a turn for every occupied city: garrison, Walls, health, friends within 2 and 4 tiles, Fighter cover, visible enemies, every hit with its distance. `seen` means the attacker was in the owner's view at the start of the turn; `base-known` means only that the aircraft's base city was on the owner's map. Then the planned alternatives, and what the validator said about Walls and moving the garrison.
- `more.log`: seven stronger variants added after seeing the first results (four relief units; changes from the capture turn on, marked `^`; more combinations).
- `rules.log`: the relief rule with no hindsight (`R`; `R?` only while an enemy is seen within four tiles), and `N`, master's play with the owner's diplomatic orders removed.
- `replays-summary.txt`, `rules-summary.txt`: the counts. `sum.py`, `rules.py`, `mk.py` make them.

Known limits: the 60 empires in `rules.log` were chosen because they captured or lost a city on seed 0, so seed 0 of `C` is high in captures. Seeds 1 and 2 show the same direction. The first job list had wrong position names for some empires; that run failed and was thrown away.

Correction (2027-01-01): `M` (promote or upgrade the garrison) never changed an order (`mends: 0` everywhere). Upgrades are illegal in an occupied city and no promotion was left to take, so its rows equal the control and `FRGM` is really `FRG`.
