## 2027-01-01: Only the first copy of a unit can use its progress (#4975)

- A production option’s `turns` describes building that item now. At 77/80 and +11 Production, both the active Hoplite and its queued copy showed 1 turn.
- Look for the same unit anywhere earlier in the queue. Only the first copy can resume saved work. Later copies use the full cost at the current rate (8 turns here) and show no kept progress.

## 2027-01-01: Idle Production goes to the first build (#5064)

- Sarai had 14 Production stored and made 7 per turn. Starting a Spearman immediately would take 10 turns. Behind an Archer it took 12, because the Archer used the 14.
- A waiting item keeps its own saved work. Projects leave the idle store available for the first build. Show each waiting estimate in the queue and omit the start-now estimate on buttons marked Queued.
