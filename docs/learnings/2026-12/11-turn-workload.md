## 2026-12-11: Measuring planning effort in the browser

- The order tape loses edits made and undone within the turn. Frame telemetry samples pointer movement for latency, which can dwarf the number of clicks. Count gestures and order edits separately, and compare them with the submitted orders.
- The first browser test recorded one tap and zero of two mouse clicks on the same control. A capture listener for blur cleared the gesture when the previous control lost focus during pointer down.
- Listen for blur on the window itself. The test now verifies the two clicks, one tap, three edits and an automated next turn after Continue with the worker on and off.
- A reload restarts the counters mid-turn. Including the resumed turn makes a long turn look cheap. Mark that row as partial and exclude it from workload summaries. Keep complete turns with zero inputs so automated turns still count.
