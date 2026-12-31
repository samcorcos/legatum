# A model can be cut off at a line without a new pipeline

2026-12-31, #4440. A caravan comes out of its gateway a piece at a time. The vertex shader moves every corner past the gate line back onto that line (`rides` in `models.wgsl`), so the hidden part is pressed flat behind the dark opening. No pixel is discarded, so depth, shadows and the far copies work as for any other piece. The two ends travel in `Stand::tip`, which a caravan does not use otherwise, and `tint[2] = 254` says so.

The cut leaves a flat end. Something has to stand in front of it: here the gateway's dark face, 0.5 behind its front, with the cut at 0.6.
