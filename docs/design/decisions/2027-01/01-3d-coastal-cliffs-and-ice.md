# The 3D coast follows the land behind it (2027-01-01)

**Decision (graphics lead, #4468).** A player at normal zoom should be able to tell a beach, an icy shore and a rocky cliff apart. A different colour alone was hard to see from that far away.

- Low ground meets the sea in sand coloured by the ground behind it. The beach narrows on points and near fields, yards and roads.
- On tundra the edge is ice. Its painted chips change the signed distance to the water by at most 1.5 map units, only within three units of the shore.
- Hills and mountains end in low cliffs. The same scanned rock as the high ranges shapes the ground mesh. The foot stays inside the previous boulder strip, at most 2.5 distance units out to sea. The cliff dies away at river mouths.
- The ground pages hold the broken foam. A few thin breakers move over sand at the same slow rate as the boats. The page marks their path in the top four percent of water gloss. Keeping foam off high ground stops it climbing the cliffs.
- Shallow water must remain easy to distinguish from deep water. Early ships cannot enter the latter. The board keeps its existing shoreline and hex centres for placement and reads only the seat’s map.

The change adds no mesh, picture or draw pass. It supersedes the moving foam and shoreline boulders in the [earlier sea and shore decision](../2026-12/27-3d-sea-and-shore.md).
