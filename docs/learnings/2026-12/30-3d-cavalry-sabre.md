## 2026-12-30: Check a mounted cut from the playing camera

- The Cavalry sabre looked as if it went through the horse’s head. Even when the blade and head were apart in the model, they overlapped on screen. In the east view, only 20% of the blade’s projected length lay a pixel clear of the rider and horse over the five frames around contact.
- Moving the cut to the rider’s right raised that share to 68% before the blade changed. The blade still disappeared when seen edge on. At 1.25× zoom the game uses the far copy, whose projected blade averaged just 0.20 px across at contact facing north-west. Check both the clear length and the width, then watch the film against the ground, the horse and the coat.
- The far and middle copies now share the same facets and painted reflection. The thicker far blade averages 1.03–1.24 px across at contact. Its five-frame clear share is 69% facing east and 65% facing south-east. Switching to the middle copy costs 0.23–0.28 px. The cut is still hard to follow at the instant of contact. The narrower inspection blade still loses 0.36–1.71 px when the game switches to it at 3.4 device pixels per map unit.

Run this from the repository root after building the pack. The five numbers for each copy locate the first ring of the blade, the number of rings, the sides per ring and the start and end of the whole weapon in that copy’s vertex array. The end is exclusive. Check the indices again if the parts or their order change.

```sh
python3 tools/art/tabletop/units/weapon_read.py cavalry --reach .5 \
  --near 6569 11 4 6565 6881 --middle 3871 3 4 3867 3991 --far 2323 3 4 2319 2374
```

The check projects the packed poses for a 1000 × 600 view on level ground. It counts a frame when at least half the blade’s centreline clears the figure by one pixel. The base, opponent, badges and effects are outside that calculation.
