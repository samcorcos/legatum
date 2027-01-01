# Lumber Mills, Oil Wells, Saltpetre Works and Quartz Mines on the 3D map (2027-01-01)

The lead approved the first pictures for #5051. These four works follow the [larger house](01-3d-works-follow-the-small-house.md).
They replace the size in the [31 December decision](../2026-12/31-3d-works-share-the-towns-scale.md) for these four alone.

At normal zoom the mill has pale log ends and a moving wheel, the well a tall derrick, the
saltpetre works open timber vats and the quartz mine pale six-sided crystals. On sand the
well stains its yard and sand shows through the quartz spoil. Neighbouring mills, wells and saltpetre works
face different sides of their hexes where there is room. Neighbouring quartz mines are mirrored or turned a little.
With a unit wider than a Horseman on the hex, all four works use the same
compact arrangement as between roads. The drill and conveyor keep moving.

With one Tank on each kind of work and a second work of each kind standing free, the eight works
take 16 draw calls across the camera and shadow passes at 1.25×, up from 8 on master. This is
the worst case for mixing the two layouts. We accept the extra calls to keep the rings visible.
Mine and Quarry already draw their full and compact layouts separately.

A work keeps its side of the hex when a unit arrives or leaves. Turning it then would move it away
from its worn, levelled ground and the gap in the trees. We accept five Tank views where the visible
owner colour drops by more than 3% against master, at most 9.7%. The work hides a short stretch
at the back of the ring. The reviewer could still read the ring plainly in both headings at both
zooms, and many other Tank views show more of it.

## References

- The [Norsk Folkemuseum sawmill](https://norskfolkemuseum.no/en/waterpower) is a “simple timber-frame building” with waterwheels that move the log.
- The [Drake Well Museum photograph](https://www.drakewell.org/assets/documents/Annual-Report-2024-25-compressed-1.pdf#page=10) shows the tall, tapered wooden derrick at an early well.
- The [National Park Service inventory of Mammoth Cave](https://npgallery.nps.gov/GetAsset/d1753e15-b954-4c2e-a650-353d543e012f#page=7) describes “rectangular leaching vats” of oak and poplar used during the War of 1812.
- [Cambridge’s mineral collection](https://p1acollections.esc.cam.ac.uk/p1acollections/exhibits/show/minerals/quartz.html) describes a “hexagonal prism surmounted by a hexagonal pyramid”. The crystals are enlarged to identify the material beside the industrial conveyor.
