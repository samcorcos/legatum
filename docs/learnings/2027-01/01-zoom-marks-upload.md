# The first zoom can wait for the canvas of map marks (#4904, 2027-01-01)

On Chromium WebGPU with Intel UHD 770, High at 1440×900, zooming from 1.25× to 4.8×
in two seconds took up to 379 and 387 ms between map frames on `09682248`.
Blocking all three close-up packs still gave 377 ms. The turn-20 alliance save
had a German Spearman and a Settler placed beside Amyclae before loading.

In the 387 ms gap the renderer waited about 182 ms for space in the graphics
queue. Two unit packs then took one animation frame each to install (10 and
12 ms of work). The next frame spent 169 ms in `copyExternalImageToTexture`
for the canvas of borders and other marks. The packs' own paint copies took
about 2 ms each. The shaders were already built.

Every repaint of `TablePage` ends with WebGPU reading the entire canvas.
Requesting a 2D context with `willReadFrequently` lets the browser keep those
pixels in main memory. In a paired trial, synchronous marks copies fell from
76–188 ms to 16–28 ms, but the longest gap still reached 301 ms. Check both
drawing and copying when testing other graphics chips. The browser may trade
faster copies for slower drawing.

## Intel UHD 770, 1440×900

Two more pairs on rebuilt pages, in milliseconds. Each row gives the longest
gap in each run, except for the start time and the cost of each copy.

| Turn 20 | Default canvas | Frequent reads |
| --- | --- | --- |
| First zoom | 370 / 342 | 200 / 200 |
| Warm zoom | 292 / 257 | 165 / 164 |
| Pan | 118 / 101 | 64 / 81 |
| Time to playable map | 5280 / 4820 | 4990 / 5006 |
| Marks upload during first zoom | 100–185 | 12–28 |

GPU timestamps grouped by render target showed that painting newly visible
ground (`page sheet`) alone took 109 and 116 ms in the slowest GPU frames
with the hint. The zoom still needs work (#3820).

## Apple Metal 3, 2880×1800

Chrome, three pairs per save. Times in milliseconds. The late save named
`p892-fighter-t204-1432` opens at turn 207.

| Scene | Default canvas | Frequent reads |
| --- | --- | --- |
| Turn 20, median marks copy | 0 | 11–13 |
| Turn 20, longest warm zoom and pan gaps | 19 | 32–33 |
| Turn 207, median marks copy | 0 | 49–64 |
| Turn 207, longest first zoom gap | 23 / 23 / 27 | 95 / 96 / 113 |
| Turn 207, longest warm zoom gap | 19 | 83 / 88 / 88 |
| Turn 207, longest pan gap | 19 / 21 / 23 | 79 / 79 / 78 |

The default canvas kept the 95th percentile at 18–20 ms. Start time was
unchanged. A build overlapped the last trial only. A hint that nearly halved
one chip's pauses more than quadrupled some on the other. Test changes to
canvas storage on both. Only opt in on a known Intel device, using the map's
own canvas configuration each time the renderer opens.
