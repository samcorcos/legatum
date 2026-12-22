## 2026-12-22: A SwiftUI `ScrollViewReader` inside the scroll view moves nothing

- **Cause:** `PickerList` put its reader around its rows, while the `ScrollView` belonged to the page or sheet around it. `scrollTo` only looks at scroll views inside the reader, so the row the advisor named stayed below the fold with its ring. It compiles and fails silently, and the Rust tests check only which row is advised.
- **Fix:** `AdvisedRowReveal` (`NativeKit.swift`) goes around the scrolling container at both places that show a `PickerList`. A new place needs it too.
- **Proof:** the tour pages `production-advised-sheet` and `production-advised-page` (`mobile/ios/screens/BuildPages.swift`) open a list whose advised row is the eighth. Look at the pictures: the pages pass once the advice is there, whether or not the list moved.
