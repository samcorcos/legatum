# 3D units show a finer model from close by (2026-12-31)

**Decision (user).** "The further you zoom in, the higher quality the units need to be", with "much, much more detail than we have today at
the zoomed in levels". The simpler models stay for the zoomed-out view, "because it keeps performance, and you can see them just fine".
Models load as they become relevant. (#4543)

**How it works (chosen by the lead and the builder, open to change).**

- A unit may have a second pack, `unit-<name>-close`: a finer mesh in two levels, with its own paint. It has the skeleton of
  `unit-<name>` and no movements of its own, so both copies always stand in the same pose.
- It shows from 4.2 device pixels to a map unit, and goes back below 3.8. On a sharp screen that is about 2.1x and 1.9x zoom, on a plain
  screen 4.2x. It is fetched from 3.2, only after a first picture, and never below 1.5x zoom. The lighter copy shows until it is here.
- At most 128 MB of graphics memory goes to all of these packs, and 32 MB to one. One that no unit near has used for 30 seconds is let go.
- Shadows, and aircraft in the air, keep the lighter copy.
- If a finer pack is missing, fails or is switched off, the map plays as before.

**No normal map for now.** It would take as much memory again as the paint, and one more texture read for every pixel. From close by there
are enough triangles to model folds, straps and fingers. The manifest has room for one later.
