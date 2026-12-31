# The view already names every technology a joined empire has that you lack

**2026-12-31, [#4797](https://github.com/samcorcos/legatum/issues/4797).**

- `TechOption::cheaper_from` lists, for each technology you lack, every empire joined to you by an open trade road that knows it. If a joined empire is missing from the list, it doesn't have that technology, or its people skip it (`data::tech_skipped`). So add an unnamed prerequisite only when its people skip it, as Egypt skips Bronze Working. Adding the others invented 25 discounts on old saved positions, and leaving out the skipped ones let a sampled Egypt research Bronze Working.
- **Check whether the live game reaches the code before you measure an AI change.** `determinize` runs only for search settings with `k` of 1 or more, or stance search. `live_normal` and `fast_normal` have `k=0`, so `human_bench.py` and recorded games can't show any effect of a change there. Compare the imagined positions with the real view instead.
- **Say how saved positions were loaded.** `decode_state_unchecked` and `parse_state_for_rehash` add technologies split off since the save. `parse_fixture` with `stored_state` doesn't. The same 59 scenarios offer 272 discounted prices one way and none the other, and a reviewer couldn't reproduce our figures until we said which.
