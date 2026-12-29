# Great Work construction stills

All nine tile-placed world wonders of the `#499` roster (`building-greatlibrary`,
`building-maribdam`, `building-grandcanal`, `building-venetianarsenal`,
`building-suezcanal`, `building-highlandparkfordplant`, `building-bletchleypark`,
`building-kennedyspacecenter`, and `building-fab18`) have three transparent
construction stills (`stage1` footings/earthworks, `stage2` half-built structure,
`stage3` nearly complete/scaffolding). The `-256` and `-128` files are Lanczos
downscales of each 1254 px stage. The eight newer wonders' stages were added in
`#792` as image edits of each finished master, keyed, fitted via
`docs/design/unlock-art/masters/wonder-fit.json`, and graded with
`tools/art/wonder-art.py stage`. The stages of the retired Pyramids, Hagia Sophia,
Grand Bazaar, Royal Arsenal, Eiffel Tower and ITER were removed with them (git
history keeps them and their prompts).

The stages were image edits of their finished masters, with their construction
prompts saved beside each full-size image. The designer approved the Great
Library's stage concepts on 2026-10-24. Its full-resolution stages were then
registered to the finished master by matching ground details or foundation
corners. On 2026-10-25, `tools/art/landmark-atlas-edit.py` applied one restrained
map-palette and ground-edge edit to all three masters and their stages. It reads
the approved source pixels from the recorded base commit, preserving their
construction content and alignment. The derivatives were regenerated from the
edited full-resolution files. They are covered by `LICENSE-ART` (All Rights Reserved to the extent rights exist) like the
rest of the painted set.

The Yam Relay Station (`building-yamrelaystation`) also occupies a chosen tile under
the wonder-tile rule. Its three 1254 px edits show circular footings, exposed
lattice yurt frames, and partially covered roof ribs, with matching 256 and 128
px derivatives. These were added after the original stage set; the designer has
not reviewed their alignment or construction clip yet.

Egypt's Royal Tomb (`goal-royaltomb`, 2026-11-25) is a faction-goal landmark with the same
three stages, made the same way with `tools/art/wonder-art.py` (master and stages registered
by `wonder-fit.json`): the levelled enclosure footings, the wall and mastaba at half height,
then the precinct nearly complete with the small pyramid unfinished. Its painting starts warmer
than the world wonders, so `tools/art/goal-landmark-grade.py goal-royaltomb 0.62` then took the
stages (and the map copy in `../landmarks/`) down to the wonders' map saturation. Prompts are
beside each full-size stage. Stage 1 was repainted on 2026-11-25 so its footing traces the finished wall's
square corners. The finished tomb swaps in on the map with the +2 VP seal and no rise, like a finished world
wonder while construction animation is off (Sam, 2026-11-25).

**Alignment rule:** each stage's camera, scale, structure footprint and ground
patch stay registered to its finished master. Review the Great Library stages at
50% opacity over its master in
`../../../../docs/design/construction/great-library-stages-sheet.png`.
Regenerate that sheet with
`python3 docs/design/construction/regenerate-stages-sheet.py` after changing a
Great Library PNG. Structural changes between stages are intentional; movement
of the site or footprint is not.

**Wall footings, edge colour (2026-12-29, #4054):** `tools/art/wall-edge-despill.py` removed leftover
magenta key colour from the partly transparent edge pixels of `constantinople-walls-stage1` and
`renaissance-walls-stage1`, then resized their 128 and 64 px files. Alpha and solid paint are unchanged.
