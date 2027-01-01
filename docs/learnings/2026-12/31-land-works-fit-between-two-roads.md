## 2026-12-31: a land work fits any road if it fits between two roads

- Roads leave a hex through the middles of its sides, and a work is laid out round a corner. So a layout that is clear between two
  neighbouring roads is clear for all 64 sets of roads by turning alone. There is no need to search for places or to store an offset.
- That room is about 14 units wide at 25 units from the hex's middle, with the bends a road takes. `CLOSE` in
  `tools/art/tabletop/works.py` puts a compact layout there.
- The ground shader reads a work's place in `WORN` from 5 bits, so there is room for 32 entries. 29 are used since #5051, which
  did without compact layouts for the Pasture and the Ranch. Past 32 it needs another bit.
- `YARDS` in `ground.wgsl` must be as many as `WORN` has. While it was too low, towns read the worn ground of a work, and some had a
  brown ring round their Walls. A test compares the two now.
- `legatum-run` sends a render test to this machine's own queue as graphics work. For the tests that draw nothing, use
  `--anywhere --out FOLDER`, with a folder inside the repository.
