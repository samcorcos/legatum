# Land works and fish share the towns' scale on the 3D map (2026-12-31)

**Since 2027-01-01** the size given here no longer holds for the Farm, Pasture, Mine and Quarry: [`01-3d-works-follow-the-small-house.md`](../2027-01/01-3d-works-follow-the-small-house.md).

The [Lumber Mill, Oil Well, Saltpetre Works and Quartz Mine](../2027-01/01-3d-four-more-works.md) and
[irrigated Farms and fishing places](../2027-01/01-3d-irrigated-farms-and-fishing.md) also changed size on 2027-01-01.

**Decision (lead, #4540 and #4538, from principle 8 of the [Principles of Design](../../principles-of-design.md)).** On the 3D map
every land work and every fishing place is drawn at 62% of its old size, by the same factor for all of them, wherever they stand. A
work's sheds are now about as high as a town's houses. The fish are smaller by the same factor.

**Why.** Principle 8 says that houses, walls, land works and wonders share the towns' scale. The works did not: the lumber mill was
7.8 high beside houses of 2.6 to 3.6, and a fish was as long as three houses.

**Roads and rivers.** A work keeps off the roads and out of the water by turning by whole hex sides, never by shrinking. Two
neighbouring hex sides without a road leave room for all of it. Where there are none (three roads that part evenly, and most
junctions of four roads or more), or where a river takes the room too, the work stands in a compact layout: the same buildings at the same
size, with fewer stacks, heaps, vats, cattle and pens round them. A plain Farm is small enough to need no compact layout.

**One order for all that is in the way.** #4599 (#4496) settled what a work gives way to beside water and a growing town, when works
were too large to keep off every road. Now `Feet::place` in `crates/render/src/board/works.rs` weighs all of it in one search:

1. What is there today: river, sea, a bridge's ramps, and a town next door at its present size.
2. The hex's roads.
3. Room for that town to grow. It only decides between turns that are equal on the first two.

The compact layout is tried only where no turn of the whole work is clear of 1 and 2. Room to grow never asks for it. If the compact
layout is not clear either, the one that covers least stands, by the same order. So a corner may reach a road's verge
before it reaches into water.

**When a road is built, or a town next door grows into the work.** The work may turn or change to its compact layout. Its size stays.

**Rejected.** Drawing a work smaller beside a road (the first answer to #4538): two pastures side by side then had cattle of two
sizes.

**Not changed.** Camps, Ancient Ruins, tombs, wonders, harbours and units.
