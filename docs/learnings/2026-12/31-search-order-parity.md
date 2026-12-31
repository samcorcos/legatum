## 2026-12-31: Tracing changed Hard's orders (#4609)

- Search runs inside the scripted planner. Calling only its `plan` through the default `Brain::orders` left the wrapper responsible for every later step. The market and mission steps went missing until #4324. The wrapper still used the easier goal policy for most factions. On turn 180 with 5 of 10 VP, Egypt started its Tomb only when tracing was off.
- The scenario adapter described in the [December 27 note](27-seat-brain-search-brain-parity.md) copied that difference. SearchBrain, active Lazy seats and searched scenarios now use the inner brain's complete orders. The trace observes the same planner, including its memory and search events.
- Compare complete orders from fresh brains on the same position. Also check a specific expected order. Both paths could agree while omitting the same step.
