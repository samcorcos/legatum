## 2026-12-30: Five exact savings on the 3D map that saved nothing on Intel

Round 2 of the graphics performance ratchet (#3929), at `66950fad7`, Intel UHD 770, Vulkan, 2880 × 1800. No code changed. Two identical boards in one run differed by up to 3% in GPU time.

Milliseconds of GPU time for the pass each change was meant to help, with an identical second board as the control:

| Change | Pass | Before | Control | After | Largest pixel difference |
| --- | --- | ---: | ---: | ---: | ---: |
| Draw each fineness's hexes nearest first | `board`, lean 20 | 96.5 | 99.8 | 97.0 | 1 level, 1 pixel |
| Copy the depth to one sample before the contact shade | `contact`, copy included | 15.5 | 15.2 | 14.2 | none |
| `brushed_on`: find the strokes that count, then work out only those | `paint_page`, pan | 90.3 | 92.9 | 90.3 | 1 level, 14 pixels |
| `brushed_on`: carry `toss`'s sums from cell to cell | `paint_page`, pan | 144.1 | 139.1 | 141.9 | none |
| The same, and skip cells no stroke can reach from | `paint_page`, pan | 144.1 | 139.1 | 148.8 | none |

The depth copy may save about 1 ms of its own pass, which is lost in the whole frame. The first three rows are a real turn 210. The last two are the denser `late48x28`, so don't compare them with the first three.

**Where the time goes** (`late48x28`, one part off at a time; these change the picture):

- Still view, 107 ms: all of `ground_color` 46 ms, the 16 shadow samples 5 ms, 13 of the 14 contact samples 5 ms, eightfold filtering of the stored paint nothing measurable. The parts were not measured to add up.
- Panning, 239 ms: `paint_page` 131 ms for about 27 pages a frame. With one stroke tested in place of 27 it takes 49 ms. With no `land` at all it takes 69 ms.
- With 13 of its 14 samples off, the contact shade still takes 8.7 of 14.0 ms. A one-sample copy of the depth did not remove that either.

**What the driver makes of `paint_page`.** About 18,500 instructions, and only at a width of 8 (`INTEL_DEBUG=fs`). It is as narrow with the strokes off, so width does not explain what they cost. Why skipping a third or so of the cells saves nothing is not known.

**For the next round.** Counting work in the source did not predict time here. Before writing a faster `brushed_on`, find out why fewer tests did not help. Splitting `paint_page` into smaller shaders, so that the driver can run it wider, is untested.
