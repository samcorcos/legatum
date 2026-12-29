## 2026-12-28: 3D units: a tank's belt stays where it stopped when it fires

- The reworked Tank and Early Tank of #3764 (`unit-tank` and `unit-landship`, 51 and 45 bones) carry each link of their belts on a bone of its own and rest in their march,
  wherever it stopped. The older packs of the same names have no march, so none of this touches them. The shot and the fall of the new ones start in the pose they were modelled in, so every link jumped back by up to one link as the gun fired, and again when the clip ended.
- Every clip of these packs starts from the modelled pose, so it can be laid over the march: the shader takes a bone where the march left it, then moves it as
  the clip does (`pose` in `models.wgsl`, as it already did for the Field Cannon's wheels). No pack has to change, and it costs a second look at the poses only while such a piece fires or falls.
- A pack with a `gait` never had this: there the ground turns wheels and runs tracks under every clip.
- Measured with half a link to go: 21,839 pixels of the Tank of #3764 changed between resting and the first frame of its shot, now 89, which is the size of the change that any shot makes at once.
- The bench reads a folder of packs; `crates/render/tests/board.rs` only reads the checkout. A comparison that shows no change at all may be drawing the wrong packs.
