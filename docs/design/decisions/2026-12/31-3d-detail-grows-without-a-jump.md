# Zooming in adds detail to the same model, with no visible change of model (2026-12-31)

**Decision (user).** Other games "have a jump, where you can clearly see that it just switched models", as if "things pixelate for a
2nd and then they kind of settle". He does not want that. The target is "never a clear moment where it cuts over": "zooming out is
really just like subtracting triangles and subtracting detail. And zooming in is just adding those to the same underlying model." This
also holds "while it's moving": "It's just like new details get layered on."

**What it means (lead).** It applies to units first, then to towns and whatever else gets close-up detail.
- A finer model starts out looking exactly like the coarser one, and its shape and colours then change gradually with zoom. This is a
  known technique called geomorphing. Zooming out reverses it.
- Finer models are made by refining the existing model. Both use the same skeleton, poses and clock.
- Detail that arrives late starts at the simpler look and catches up over about half a second.
- Proof is a film of a slow zoom from 1.25x to 4.8x and back, with the unit standing and marching. The change between neighbouring
  frames shows no spike when the finer model takes over.

**Why.** The renderer changes copies at a set size on screen. A similar outline makes that less noticeable but does not remove it. This
replaces the plan to hide a sudden change in [units gain much more detail](31-3d-detail-grows-with-zoom.md).

**Issue:** #4543. Towns: #4454.
