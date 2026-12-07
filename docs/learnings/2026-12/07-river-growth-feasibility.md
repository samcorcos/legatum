# The offline river-start shortlist found no faster route for the slowest capital
<!-- 2026-12-07 | Design and map generation | Refs #1013 -->

Keep the shipped starting placement. The [earlier river-Food placement comparison](07-river-placement-comparison.md) worsened the gap in capital growth. A bounded search using actual turns to population 2 did not find a one-seat replacement that helped the slowest capital without also speeding up the fastest.

## Method

Use Rules 118 at master `712fc795` and the offline runner preserved in commit `411fc465` of #1097. Compare eight-player 48×32 maps on seeds 73001–73088, with rosters from the earlier comparison, and fresh seeds 75001–75088. Each cohort rotates the faction pool across seats. Barbarians are off. Egypt selects Grow on turn one and the other seats submit no orders.

Start with the shipped accepted layout and its feasible candidate pool. Take at most four alternatives per seat in existing site-quality order. For each one-seat replacement, run the normal India reassignment, terrain balancing, resource and wonder placement, and validation at that same generation attempt. Resolve actual capital growth for every legal result. Accept an alternative only if the last capital reaches population 2 earlier and the first reaches it no earlier. Separately clear river masks from a clone of each resulting initial state to measure how much rivers change the spread in growth.

## Results

| Metric | Reproduction cohort | Fresh held-out cohort |
| --- | ---: | ---: |
| Maps | 88 | 88 |
| Legal alternatives evaluated | 1,434 | 1,297 |
| Maps with an accepted replacement | 0 | 0 |
| Maps with a river-driven gap of at least two turns | 83 → 83 | 83 → 83 |
| 90th-percentile spread in actual growth | 5 → 5 turns | 6 → 6 turns |
| Median capital population-2 turn | 10 → 10 | 10 → 10 |
| Capitals with a river center / a river in the first ring / a coastal start | 93 / 226 / 28, unchanged | 105 / 230 / 22, unchanged |

The shipped map, terrain, and start coordinates reconstructed exactly for every tested seed. All 13 ordinary map generation tests passed with the measurement runner present. The current diff retains these results, with the runner available in PR history.

The shortlist missed the 20 percentage point reduction target in both cohorts. It covered up to four legal one-seat options per seat in the existing ranking and cannot rule out other shortlists or coordinated moves across seats. End this placement pass and retain the released generator.
