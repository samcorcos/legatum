## 2026-12-25: The same 3D board can give two pictures

- **Under load, a long draw blends its values a little differently from picture to picture,** at the edges of triangles and by a level or so. Likely the graphics chip cuts the draw in two; that part is inferred. One flat (unblended) value among those a vertex hands on cured it, 0 odd pictures of 512 against 6 of 256. So a value that must be exact is passed flat, and a long draw hands on at least one flat value.
- **The same paint in another place of the store rounds another way.** Where a page of painted ground lies depends on the views before. Compare two boards exactly only when both were shown the same views in the same order and got their packs in the same order.
- **A picture is a weak test for what grows or stands where.** Leaving out a replanting rule changed no compared pixel. Compare the lists the board works out.
