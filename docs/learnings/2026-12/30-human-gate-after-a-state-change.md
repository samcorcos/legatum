## 2026-12-30: The human gate can't pair positions whose opening state a rules change alters

- **Cause:** stockpiles (rules 206; 204 when measured) give a position saved before them ten turns of deposit income in stock, so 11 of the 14 checkpoints open with a different state hash on the two builds. `tools/sim/human_bench.py report` refuses to pair those.
- **What worked:** run each build on its own checkout and positions, relabel the candidate's hash in a copy of its results, and say so beside the verdict.
- **Check the opening before blaming the AI:** `war-sparta-next-door-t101` went from 16 of 16 to 0 of 16. With every empire's opening stock emptied it is won 4 of 4 again.
- **Both builds need the same master:** an earlier run of this gate compared a branch without #4182 against a master with it. Merge the baseline commit first.
