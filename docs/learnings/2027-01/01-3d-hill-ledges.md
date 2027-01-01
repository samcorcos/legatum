## 2027-01-01: Keep hill paint independent of the optional mountain pack

Ground pages lie flat. A downhill brush stroke on a slope with two units of rise per unit of run covers more than twice its length on the surface. The hill shader now projects the stone using height and the direction the slope faces. It checks the rise across 5.6 map units to avoid drawing thin rock scratches on small bumps.

The first version sampled the high range picture whenever it was available. A late download could then change a hill the next time its page was painted. The range drawing test measured a change of 111 colour levels on a hill ledge where the limit was two. Even a hill far from a range could depend on when its page was painted. Compare a fresh board with the pack installed against one without it, as cached pages can hide the fault.

The 128 × 128 height scan in `cliff.u8` made hills independent of the download but lost the cracks between blocks at close zoom. Keep it for the coast and range shapes. For hills, `tools/art/tabletop/hill_stone.py` cuts a 256 × 256 tile at the original density from the height channel of the 512 × 512 picture. Crossfade the edges so the tile repeats without a seam, then angle it across the slope to break up repeats.

At land initialisation the renderer derives slopes and local contrast from this tile and uploads a 256 KiB texture. The tile adds 65,548 bytes to the uncompressed data including its header, or 42,974 bytes compressed separately with Brotli. Painting a page needs no extra draw pass and cached frames need no extra samples.

Two blind judges found the stone on grass and snow unconvincing. The first preferred the new hills in 14 of 15 pairs but faulted the strip of pale stone on grass and the blue line on snow. Breaking the stone into shorter outcrops and changing blue to grey-brown helped at play zoom. The second judge still saw clay on grass and mud on snow, and preferred the new hills in only 7 of 15 pairs. We dropped the outcrops on both grounds. Weight the dry stone by the same blend of plains and desert used to paint the ground so the transition does not trace a hex edge.

On desert, retaining 60% of the original light on sunny faces made the bands too faint at play zoom. At 35%, the worst turn in the lone hill drawing test scored −24.2 against the unchanged limit of −25. Check all eight turns on both grounds when changing this light.
