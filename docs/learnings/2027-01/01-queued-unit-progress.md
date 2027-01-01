## 2027-01-01: Only the first copy of a unit can use its progress (#4975)

- A production option’s `turns` describes building that item now. At 77/80 and +11 Production, both the active Hoplite and its queued copy showed 1 turn.
- Look for the same unit anywhere earlier in the queue. Only the first copy can resume saved work. Later copies use the full cost at the current rate (8 turns here) and show no kept progress.
