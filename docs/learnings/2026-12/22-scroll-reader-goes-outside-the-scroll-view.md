## 2026-12-22: A SwiftUI `ScrollViewReader` inside the scroll view moves nothing

- **Cause:** `PickerList` put its reader around its rows, while the `ScrollView` belonged to the page or sheet around it. `scrollTo` only looks at scroll views inside the reader, so the row the advisor named stayed below the fold with its ring. It compiles and fails silently, and the Rust tests check only which row is advised.
- **Fix:** the reader goes around the scrolling container (`PageFrame`), as in `ResearchList` and `ProductionList`, which replaced `PickerList`. A new list needs it too.
- **Proof:** the tour page `production-advised` (`mobile/ios/screens/BuildPages.swift`) opens a list with an advised row; its picture shows whether the list moved by itself.
