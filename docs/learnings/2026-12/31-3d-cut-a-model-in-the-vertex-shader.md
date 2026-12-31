# A model can be cut off at a line without a new pipeline

2026-12-31, #4440. A caravan comes out of its gateway a piece at a time. The vertex shader moves every corner past the gate line back onto that line (`rides` in `models.wgsl`), so the hidden part is pressed flat behind the dark opening. No pixel is discarded, so depth, shadows and the far copies work as for any other piece. The two ends travel in `Stand::tip`, which a caravan does not use otherwise, and `tint[2] = 254` says so.

The cut leaves a flat end. Something has to stand in front of it: here the gateway's dark face, 0.25 behind its front, with the cut at 0.3.

Two faults the first version had, both found by the reviewer:

- A long caravan keeps the place of its rear wheels from frame to frame. Hidden inside a town it kept those of the road it came in by, and came out through the gatepost. While hidden it now forgets them, and the road inside counts as a straight line on from the gateway (`Way::part`).
- The gateways and the caravans are two packs that load one by one. Something that hides a cut has to be there first, so nobody shows without it.
