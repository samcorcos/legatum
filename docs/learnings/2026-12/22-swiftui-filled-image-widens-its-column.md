# A filled image in SwiftUI widens its whole column (2026-12-22)

Issue 2456. On the iPhone, the moment plates' words ran off the right edge.

- `.aspectRatio(contentMode: .fill)` gives an image the width its height asks for (a 16:9 painting 500 pt tall is 889 pt
  wide). `.frame(maxWidth: .infinity)` never makes a view narrower than its content, and `.clipped()` cuts only the
  drawing. The column around it takes that width, so its text wraps past the screen.
- Give the painting an exact width: read it from the page's `GeometryReader` and use `.frame(width:height:)`.
- Short lines hide it: they start at the left edge and look right. Check with the longest line, at 320 pt.
- Found by reading the code; Simulator pictures had not yet confirmed the fix when this was written.
