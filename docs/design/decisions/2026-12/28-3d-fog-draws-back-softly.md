# On the 3D map, the fog of war draws back softly (2026-12-28)

**Decision (issue #3651, part of the round of small motion the user asked for after liking the surf).** Land a unit has just
found comes out of the fog in about three quarters of a second, nearest the unit first.

**What it means.**
- The rules alone decide what the seat may see. The easing can only show that land later, never sooner, and nothing on the way
  tells of land that is still unknown.
- Units, towns, works and the page's marks are never held back. Fog that comes back closes at once.
- This is the one exception to "the fog stands still" in `27-3d-fog-of-war.md`: once the land is clear, the fog rests again and
  asks for no frames.
- Opening a game, changing seat, moving the camera, land out of view and being given a large part of the map at once do not play it. Nor does
  anything with Map animations Off or reduced motion.
