## 2026-11-28: Egypt's approved +50% Food change

- The maintainer chose +50% Food instead of doubling to avoid adding compensating penalties (#439). This supersedes the old multiplier decision while preserving no Production, Nile Grow and 1:1 surplus-Food construction.
- Changing the shared multiplier also requires checking qualitative thresholds: the Settler's “some/plenty of Food” thresholds still assumed double Food. They now scale with the exported multiplier and have boundary coverage.
- The city applies the fractional bonus once to its positive Food total. Per-tile display and settlement estimates use their existing integer rounding, so their rounded tile values need not sum to the city total. Tests cover odd city totals, odd tile values, and the build/Grow bank contract.
- Validate WASM snapshots against the rebuilt engine: the settlement score golden still encoded 200% Food. With the exact CI WASM artifact, only Egypt failed; restoring the 200% experiment reproduced the old golden exactly. Refreshing only Egypt for 150% restored all 24 resource tests.
