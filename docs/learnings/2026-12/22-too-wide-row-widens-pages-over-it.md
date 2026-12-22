# 2026-12-22: one row wider than the phone widens every page drawn over it (SwiftUI)

Issue 2456, pull request 2396. On a 320 pt phone the City lost plate's words and buttons sat against both screen edges,
though everything on the plate fitted. The cause was under it: the unit tray's row of five order buttons was wider than
the phone, and stretched the whole screen by about 34 pt.

- A `ZStack` takes the size of its widest child, and gives the layers that fill it that same width, centred. So a page
  that is cut off evenly on both sides may be the fault of what is under it: measure the layers below before changing
  the page.
- The row measured its own width to size its columns, so once too wide it stayed too wide.
  `.frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)` lets it be narrower than its buttons, and the columns
  then follow the phone (`UnitOrderButtons`, `UnitOrders.swift`). `maxWidth: .infinity` alone does not: without a
  minimum, the frame keeps its content's.
- Seen in Simulator pictures of `moment-city-lost` at 320 pt: cut in run 50996101396, without the fix; with its full
  margins in run 50999583458, with it.

See also `22-swiftui-filled-image-widens-its-column.md`: a filled painting did the same to its own plate.
