## 2026-12-31: hiding a change on the 3D map behind dust

- **See-through things get dark outlines from the contact shade.** `finish.wgsl` works from the depth picture, which soft puffs don't write, so the edges of a building showed on top of the dust. That shade goes by the picture's alpha: the dust multiplies the alpha down (`BlendFactor::Zero` for its own) and the edges are gone. Spray keeps its old blend.
- **A town that grows is laid out anew.** Its old houses move as the new ones come, so dust on the new houses alone showed the old ones jumping. The whole old town now stays (`Models::set_aside`) until the dust hides it.
- **One cloud over a town, not one for each house.** A puff per house looked like cobblestones.
