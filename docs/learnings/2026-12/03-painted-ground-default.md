# Painted open ground is the default; finished art can strand off the main line

2026-12-03. The painted Grassland, Plains and Desert ground (`app/src/map/groundTerrain.ts`) and the varied mountain,
forest and hill pieces were finished on a local branch on 2026-11-30, but stayed behind a `?ground=painted` URL switch
and were never pushed, so the live map kept the flat fill for over three days. The switch is gone: the painted ground
always loads, and the older pen-mark glyphs only draw when a ground texture fails to load.

Lesson: art built behind an opt-in switch on a local branch is invisible to the release. Push it as a draft PR the day
it is approved, and land the default flip in the same PR rather than as a later step.
