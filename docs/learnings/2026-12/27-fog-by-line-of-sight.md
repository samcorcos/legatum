# Fog that tells nothing is painted by the line of sight (2026-12-27)

On the 3D map (#3396) three surfaces lie under the fog of war: known land's own edge, a skirt that hangs from it, and a floor.
Their heights come from known land, so shading any of them by its own position, slope or shadow would draw that shape through
the fog. `fog` in `crates/render/src/board/ground_shared.wgsl` follows the line of sight on to two fixed flat sheets and reads its cloud
there, so all three show one unbroken picture and the seams vanish at every lean.

- The size of a pixel comes from the distance, not from `dpdx`: a derivative jumps where one surface ends and the next begins,
  and draws the outline again.
- The contact shade in `finish.wgsl` works from depth, so it darkened the hidden skirt. The fog marks itself with a low alpha,
  which weakens that shade.
- The ground and the trees both take their fade from `fog_on`. Fading only the ground left woods ending in the outline of
  their hexes.
- The 2D map's own fog marks (the parchment veil that lifts off new land, the thin lines at the edge of sight and of known land,
  the vignette) are drawn by the page over the 3D picture. Each had to be switched off there, or it put hex shapes back on the fog.
- A fog edge measured from the hexes' sides repeats their zigzag, whatever noise is added: over open sea it looked scalloped.
  `fog_on` weighs how much of the land round a place is unknown instead, so its lines run smooth across several hexes.
  How far round it looks decides both how smooth the line is and how much of a known hex it covers, and no one distance gave
  a smooth sea and a readable edge hex. It uses two, blended by how much of the known land near by is bare sea.
- Something in full fog still hides what is behind it. A fogged tree in front of a wonder cut its own outline out of the
  wonder, so `still` in `models.wgsl` moves such a tree back along the line of sight.
- A check that samples a picture must count its samples. The check for the fog off the map looked only at places outside the
  picture and passed with none. Make each leak once on purpose and see the test fail.
- Whatever small thing grows on known land needs `scatter::PROP` in its `Stand`, or it stands solid on the fog. The marks in
  that place share one number space: two branches both took 5, for ruins and for a wonder's plot, and only a conflict in the
  shader showed it. A test now keeps them apart.
