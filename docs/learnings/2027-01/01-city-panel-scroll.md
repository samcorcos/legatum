## 2027-01-01: Checking a build row inside the city panel (#4956)

- The first fix for Show Market aligned the row with the panel's outer edge. At 1000×600 that left the last five pixels behind the frame, even though the row passed the bounding box check.
- Measure the bottom of the scroll area with the panel's top plus `clientTop` and `clientHeight`. In Playwright, check that the entire row and Build button intersect the viewport and that the row starts below the sticky header. The header can cover a row that passes the intersection check.
