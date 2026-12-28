## 2026-12-28: Try a 3D map ornament on real saves before polishing it

- The birds for the 3D map (#3527) were tuned and filmed over an empty staged meadow, where they showed at a glance. In the real game
  they were a few specks among roads, signs and units, and they were dropped (`docs/design/decisions/2026-12/28-3d-no-birds.md`).
- **Run the ornament's rule over real saves first.** A flock that crosses 250 map units of open ground found a free way in 0 of 11,872
  searches over three saves (turns 20, 117 and 203). Birds that wheel in one place found room in 7%, 42% and 50% of searches in those
  saves (1000x600, zoom 1.25, looking at each hex in sight). A count like this needs no picture and no finished art.
- **Then look at a rough version in the real game,** with the page's signs on, at 1000x600 and 1440x900 and zoom 1.25. Ask whether
  someone who isn't looking for it would notice it. Polish it only if the answer is yes.
- **Size and ground.** True to scale, a bird was 1.4 map units wide, or 6 device pixels close up, and nobody could find one in a film.
  Over a wood no size or colour that was tried worked.
