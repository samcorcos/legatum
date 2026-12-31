## 2026-12-31: Land looks like copies when its colour does not change over regions

- **Cause.** Every hex of one terrain had the same mean colour, and only fine brush strokes differed. At play zoom the strokes blur
  and the flat colour is all that is left. Changes over two to seven hexes, with patches of soil inside a hex, are what the eye reads
  as different places.
- **Tune ground paint without the graphics queue.** naga turns `ground.wgsl` and its parts into GLSL, which compiles as C++ with a
  small header of vector types. A 1440 by 900 picture of a real scene then takes about 12 seconds on four processor threads. The final
  judgement still needs the real renderer.
- **Desert and dry Plains meet.** A desert that drifts to red ground looks like Plains. Keep its range pale.
- **Crowns need flat paint.** A round projection stretches the leaf paint at the top and a mirrored one makes faces. Paint laid on
  from six sides, each turned its own way, does neither.
- **The processor preview shows weaker colours than the renderer.** Paint tuned on it alone came out about twice as strong as planned.
  Measure saturation on a real picture before settling the colours.
- **A blur narrower than a hex leaves its scallops.** The shoreline's blur has to be wider than a hex's edge, and the circle that keeps
  each middle on land or water has to join the line on a curve, or its own arc shows.
- **A rock painted from halfway up looks afloat.** Its stone has to begin at the water, with dark water round its foot.
- **Open sea was painted twice.** A page painted its land first and then covered it with water. Skipping the land there made the paint of
  open sea about 60% cheaper on the processor preview, with the same picture.
- **A blurred shoreline must leave out unknown hexes, not trust the page to send nothing there.** The first version blurred every texel within 68 units, so what the page said of a hex the seat had not found moved the line beside it. `unseen_land_changes_no_pixel` caught it by four pixels, one step of colour each. The line now counts only known hexes, and runs again where a hex is found. The blur adds whole numbers: with fractions, a part redrawn alone differed from the whole map in its last bit, and so did the heights.
- **Dark gravel on a desert hill hides its shape.** It fell on the side turned to the light. Pavement now keeps to flat sand, and the stone of a desert hill is as warm as the sand.
- **A rock narrower than about two squares of the land's mesh comes out as a square post.** Boulders on the shore are 6 units wide or more, turned from the mesh's rows, and stay at the waterline.
- **Sand or shingle must cover all that the wash runs over, 3.6 units inland.** Where the grass came nearer to the water, waves broke over crops. `a_gust_leaves_a_farms_river_and_beach_alone` shows it.
- **Leaving unknown texels out of the blur was not enough.** The line still began as a copy of all that the page sent, and whatever reads between two texels reads across the edge: one byte in an unexplored hex took an oak off the hex beside it. Unknown texels are now filled from the known ones beside them before anything reads them (`run_on` in `shoreline.rs`).
- **When the coast moves, all that keeps clear of water must ask for the sea too.** Trees, hedges, reeds, deposits and land works asked only how far a river was, since the page's coast ran along the hexes. `Land::dry` answers for both.
