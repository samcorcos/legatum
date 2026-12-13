## 2026-12-13: Check the Age score sheet with a tied track

- At 1000×600, six empires at zero VP filled three rows of crests. With Triumph and the advisor visible, the sheet got 47 px for 146 px of rows (#1801). Its panel ended above the footer but its rows painted behind it.
- Check the last VP cell of every row against the visible sheet and footer. A panel bounding box alone misses overflow. Keep a tied opening alongside the spread-score example in desktop tests.
