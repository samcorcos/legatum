# `ViewThatFits` needs iOS 16; the native package targets iOS 15

**Date:** 2026-12-22 (issue #2421)

- `mobile/ios/App/LegatumEngine/Package.swift` says `.iOS(.v15)`, so `ViewThatFits` (iOS 16) doesn't compile there without
  an availability check. An Alliance row's price ("You pay 3 Gold a turn") went on its own line under the name instead.
- "They would only agree for Gold" is not always true when one side uses no Gold: a resource you give lowers the price the AI
  asks (`crates/ai/src/deals.rs`, `resource_net`). The verdict speaks of "these terms".
