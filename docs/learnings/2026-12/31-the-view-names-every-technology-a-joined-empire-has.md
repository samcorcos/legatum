# The view already names every technology a joined empire has that you lack

**2026-12-31, [#4797](https://github.com/samcorcos/legatum/issues/4797).**

- `TechOption::cheaper_from` lists, for each technology you lack, every empire joined to you by an open trade road that knows it. If a joined empire is missing from the list, it doesn't have that technology, or its people skip it. So don't work out its prerequisites and add them: on saved positions from older technology trees that invented 25 discounts the player isn't shown.
- **Check whether the live game reaches the code before you measure an AI change.** `determinize` runs only for search settings with `k` of 1 or more, or stance search. `live_normal` and `fast_normal` have `k=0`, so `human_bench.py` and recorded games can't show any effect of a change there. Compare the imagined positions with the real view instead.
