## 2026-12-28: Quartz Mine, Saltpeter Works and Oil Well: show the product, not the shed

- **Seen:** at normal zoom the Quartz Mine was a small yellow heap, the Saltpeter Works a thatched roof with tubs, and the Oil Well a thin tower. None showed what is made there.
- **Changed:** each now has its product, large and set against the ground: a pale quartz heap with a long belt up to its top and white crags beside it; pans of white crystals and rows of dark earth; an open pit of black oil, under a taller derrick. The moving parts from #3706 are kept.
- **A heap that belts fill has straight sides.** `Work.heap` is a dome, and in white a dome looks like a mound of snow. Cream, not white, keeps it apart from snow as well.
- **A far-off copy of a model is worth its room only if it is much lighter.** Six of the pack's 21 far copies on master left out less than a tenth of the triangles. `kit.bake` now drops such a copy. That took `mesh.v` well below its 2 MB cap, new shapes included.
- **Sketch the shapes before the bake.** Drawing `Work.faces` flat on the CPU, at zoom 1.25 and 4.8 and from three turns, takes three seconds and settles size, colour and layout. The bake takes minutes, and a picture from the game needs a turn on the graphics chip.
- **Dark works on a dark yard vanish.** The first Oil Well had an iron derrick, iron tanks and a brown yard, which ran together at normal zoom. Pale steel for the derrick and the pump keeps them apart from the tanks and the pit.
