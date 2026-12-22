# A SwiftUI view that measures its own width needs `minWidth: 0` (2026-12-22)

At 320 pt, with a unit selected that has five order buttons, everything on the iPhone's game screen, the pages over the
map included, was 17 pt too wide on each side.

- `UnitOrderButtons` sizes its columns from its own measured width (`GeometryReader` in a background) and starts from a
  guess of 320. Five columns of 64 pt are 320 wide, and `.frame(maxWidth: .infinity)` never makes a view narrower than
  its content. So it measured its own 320, not the 286 it was offered, and never shrank. With the tray's padding that is
  354 pt: 34 too many.
- `.frame(minWidth: 0, maxWidth: .infinity)` takes the offered width whatever the content needs, so the measurement is
  the real one and the columns shrink to 57.
- One row that is too wide in a screen's `ZStack` widens the pages over it too. If unrelated pages are cut by the same
  amount on both sides, look for the wide view under them.
- Units with four buttons or fewer look right. Check a row at 320 pt with the most buttons it can hold.
