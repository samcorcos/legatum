## 2027-01-01: Check the join between a road and a town at play zoom (#4454)

A clear edge around the paving was enough to follow the road at 1.25×.
The same edge must stop the country road paint on the cached ground and
on the close view. Otherwise dirt shows through the stone as the camera
moves closer. Keep the distance to the edge in the town's yard texture.
That lets the two views share the outline while the joints appear gradually.

A lane in the plan can pass through a house. To check whether the paving
joins up, start at the market and follow neighbouring paved texels to the
road. Count only texels inside the paving edge (alpha above 128). A lower
threshold can count the ground under a house as paving.

When changing the meaning of a texture channel by age, keep the old age
with the old texture until the buildings change under the dust. A town can
receive a second update before the first change is visible.
