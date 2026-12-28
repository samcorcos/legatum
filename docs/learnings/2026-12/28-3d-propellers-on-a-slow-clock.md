## 2026-12-28: Propellers on the 3D map's slow clock

- A disc as faint as a real one is lost at normal zoom. Seen nearly edge on over pale grass, 20 to 36% dark read as a plane whose
  propeller had been taken away, though the same disc read well on the drones, whose rotors lie flat to the eye. The planes' are about
  twice as dark. Judge such a thing at normal zoom beside the still model: the question is whether a part looks missing.
- The aircraft packs have two bones and no generator in the repository. `flight::prepare` adds the bones and a standing clip as a pack
  arrives, so no pack changed. It finds blades by their place, so `flight::FLEET` holds the hubs and the rods' ends, and its tests fail
  when a rebuilt pack moves away from them.
- A clip appended this way must be the last in the poses, as an `idle` clip in a file must, because `models.wgsl` counts back from the end.
- The amount of a disc that shows is worked out from what is missing of its blades. So the two change over together in every blend, and
  no state says which of them is meant to show.
- Green checks can be about yesterday's models. While this waited in the CI queue, all eight aircraft packs were rebuilt on master, and
  neither the review nor CI had seen them together with this. Before a merge, look for changed packs under any code that holds numbers
  from a mesh, merge them in and draw again.
