## 2026-12-27: Movement that suits the 3D map's slow clock

- The shared ambient clock runs at 8 pictures a second. The fish (#3391) swim about 3.6 map units a second, so at normal zoom
  each picture moves them roughly half a CSS pixel, and a tail beat takes about nine pictures. At that rate they need no faster clock.
- Judge a new ambient effect by its step for each picture, not by the frame rate: well under a pixel or two, and at least
  eight pictures to a cycle. Something quick, such as a jump, gets too few pictures and should be left out or redesigned.
- Whether something is too small to draw belongs in the page's (CSS) pixels, with a fade. The first fish went by the screen's own
  pixels, so on a plain 1x screen they were missing from the upper half of the opening view and popped out one zoom step later. A
  line narrower than a screen pixel also has to widen, or a ripple that reads at 2x is gone at 1x. Look at both densities.
- A moving thing that must stay in its hex needs its whole swept body checked, not its path: remembered water next door has the
  same height, so the depth test does not hide what strays there.
- The page counts water in view with the 2D map's glints, which stop at the far zoom. A 3D effect that needs the full 8 Hz there
  has to say so itself: `Board::ambient` is the rate that is asked for.
- What is drawn over the ground after it has to fade by `fog_on` itself and leave the picture's alpha alone, or it lies on top of the
  fog of war at the edge of known land.
- `Board::unsettled` is set by any town, road or work anywhere. Something worked out from the land for each hex has to be kept, and
  dropped by the rectangles `ground.lay` gives back, as the trees are. Looking for every school's water again on each change took
  41 ms in the optimised WASM build for 20 hexes with Aquaculture. Turning a work's squares once for a hex, not at each place
  asked about, made one search about seven times quicker, and keeping the result made an unrelated change free.
