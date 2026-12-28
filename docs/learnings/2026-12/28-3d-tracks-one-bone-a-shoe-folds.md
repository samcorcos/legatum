## 2026-12-28: a bone for each track shoe folds the belt, a sliding strip doesn't (#3745)

- The first version of the Main Battle Tank's track gave every shoe a bone, and moved each on by ten places in a looped `march`. **The clip
  blends its last row into its first**, so once a round every shoe was drawn back through the wheels across nine places. Films made on whole
  rows didn't show it: look between the last row and the first. It works only if each shoe goes all the way round the belt in the clip, and
  that costs a pose row for every place or two.
- The packs now use `gait.tracks` (#3750): the belt keeps its shape and its paint slides by up to one link. That cut the poses from 193 to
  84 KB and the belt no longer jumps as a strike or a loss begins, because the ground covered moves it and no clip does.
- **The strip needn't be as long as the belt.** `armour_modern.py` cuts the belt into stretches of up to eight links that all use one strip of
  ten. Each begins at the same place of a link, so the joints don't show, and each has the spare link after it that the sliding needs. At
  24 pixels a link the whole belt takes 240 x 70 pixels.
- `ahead` is negative along the strip here, because the picture runs with the belt: forward on the ground, back over the top.
- Put the gun's shield on the turret's bone. On the gun's own it slid back with the barrel and left a hole.
- **A hull that nods pushes its front guards into the belt**, because the belt stays on the ground. The dip is 0.4 of the rise, and the
  wreck settles on its tail with its nose up.
- A part that flies off needs its underside, and a check of its whole path against the posed vehicle: the turret turns meanwhile.
