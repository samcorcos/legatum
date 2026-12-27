## 2026-12-27: Gentle rises on the 3D map's open land hardly show, and break borders

- **Tried** (issue #3480): broad rises up to 15 units high and about 100 apart on open land, down to nothing at every river,
  shore and edge of the known land, with the slope eased where a piece stands.
- **Found:** at normal zoom they could hardly be told from flat land, even at 15 units, though the lowest hills stand only
  about 12 over the plain. Rises low enough never to be taken for a Hill (well under half of that) would show even less.
- **Cost:** a border hidden behind a crest broke into stripes, because `hidden_line` looks for where the line of sight leaves
  the ground, in steps, and the raised land behind the crest slipped between them. The land also has to be shaped again 65
  units round each new hex, not 44.
- **So:** open land gets its life from paint and from what stands on it, not from height.
