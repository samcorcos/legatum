## 2026-12-28: The coarsest copy of a 3D figure is the one most people see

- **Look at it by itself.** On a plain screen the coarsest copy shows up to about 1.6x zoom, and it casts the shadow of the middle copy too. The
  Barbarian Spearman's had lost most of his pelt and both boots, and his hood was a third darker (#3569).
- **The triangles were not too few, they were in the wrong places.** Pulling corners of the middle copy together
  (`tools/art/tabletop/barbarian_spearman_far.py`) gave 634 triangles against 635. The most of the outline missing at rest fell from 21% to 2%.
- **Judge every pull in several poses at once**, not only at rest, or the hem and knees come apart in the march.
- **Thin cloth falls flat.** Its two sides come to lie on each other and flicker. Keep only the side that shows more, since the renderer draws both
  faces. Forbidding such pulls instead ruined the hem.
- **Paint never has to cross a seam.** A corner that is pulled past the edge of its patch of paint keeps its old place on the sheet.
- **Turn the figure as it stands on its base** (`base.rest`) before you measure an outline, or the numbers belong to other views.
- **Compare each triangle's winding with its corners' directions.** Both faces are drawn, so a triangle lit from behind leaves no hole, only a wrong
  shade. Nine had corners that were pulled onto the edge of some cloth, where only the other side's directions were to be had. They now take
  them from the nearest corner that faces their way, and `--verify` refuses such a triangle.
- **The same script need not make the same pack on another processor.** `barbarian_spearman_far.py --verify` passes on Linux x86-64 with NumPy
  1.26.4. On an ARM Mac it makes a slightly different mesh, with NumPy 1.26.4 and 2.5.5 alike, and refuses the pack. Run it on Linux x86-64, and
  do not write the pack from a Mac.
