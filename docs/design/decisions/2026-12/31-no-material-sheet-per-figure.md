# 2026-12-31: No material sheet for each close-up figure

**Decision:** a unit's finer 3D model (#4543) has a mesh and a painted picture, and no second picture for surface direction, roughness and
metal. Its shadow keeps coming from the lighter model.

**Why:** a trial on the Spearman showed nothing at 2.4x zoom and a small gain at 4.8x: the shield boss and the skirt looked better, but the
sleeve looked like a waffle, the hair looked wet and the spearhead turned darker. It cost 11 MB of graphics memory and 275 KB of download
for one figure.

**For later, no work now:** one small set of repeating surfaces shared by all figures (linen, wool, leather, bronze and iron, hair), chosen
by a number on each corner, so that it is paid for once.

**Technical limit met on the way:** a WebGPU shader is promised 16 textures, and the map's shaders for models already use all 16. One more
has to share a texture with another, for example as a second layer.
