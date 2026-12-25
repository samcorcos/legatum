# `fixedSize` on a SwiftUI label turns its `minimumScaleFactor` off (2026-12-23, #2730)

A button label that must hug its text and still fit a narrow phone must not carry `.fixedSize(horizontal: true, …)`: the text
is then always offered its ideal width, so `minimumScaleFactor` never applies and a long city name ("Augusta Taurinorum" at 20 pt
beside a 44 pt picture) runs past 320 pt. Leave out any `Spacer` inside the label instead (that is what makes it greedy), put the
`Spacer` in the row outside it, and set only `.frame(minWidth:alignment:)`. `fixedSize` is for figures that must never truncate.
