# Farm rows at play zoom (2026-12-31)

The first version averaged the colour across all the rows when the ground page was too coarse
to show individual plants. At 1.25 the result looked like patches of brown and green grass.
A thin bank between plots helped, but the direction of the rows mattered too.

In `crops.wgsl`, use the same position across a row for two scales of detail. As individual
rows fade, show a lighter and darker pair. Fade that pair too when it spans fewer than four
texels. Check a slow pan as well as stills, since the ground pages change resolution in steps.

The outer edge of an isolated farm still looks rounded. A future pass could end small plots
along roads and hedges. Keep the shared edge test, since an inset applied to every plot can
leave grass between adjoining farms.
