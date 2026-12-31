# 3D units show a finer model from close by (2026-12-31)

**Decision (user).** "The further you zoom in, the higher quality the units need to be", with "much, much more detail than we have today at
the zoomed in levels". The simpler models stay for the zoomed-out view, "because it keeps performance, and you can see them just fine".
Models load as they become relevant. (#4543)

**No moment where it changes over (user).** "There's never a clear moment where it cuts over": "new details get layered on", and "zooming
out is really just like subtracting triangles and subtracting detail". A first version changed copies at a fixed zoom and was dropped.

**How it works (chosen by the lead and the builder, open to change).**

- A unit may have a second pack, `unit-<name>-close`: a finer mesh in two levels, with its own paint. It has the skeleton of
  `unit-<name>` and no movements of its own, so both copies always stand in the same pose.
- No copy is swapped for another that looks different. The finer mesh starts out exactly as the lighter one, and its shape, colour and
  shading grow out of that as the view comes nearer. Zooming out takes them away again by the same steps. How far it has grown depends on
  the zoom alone.
- The first level grows between 4.2 and 6.4 device pixels to a map unit, the second between 6.4 and 9.6. On a sharp screen that is from
  2.1x to 4.8x zoom. On a plain screen it begins at 4.2x.
- It is fetched from 3 device pixels, only after a first picture, and never below 1.5x zoom. The lighter copy shows until it is here. One
  that comes late grows from nothing, about half a second a level.
- At most 128 MB of graphics memory goes to all of these packs, and 32 MB to one. One that no unit near has used for 30 seconds is let go.
- Shadows, and aircraft in the air, keep the lighter copy.
- If a finer pack is missing, fails or is switched off, the map plays as before.

**No normal map for now.** It would take as much memory again as the paint, and one more texture read for every pixel. From close by there
are enough triangles to model folds, straps and fingers. The manifest has room for one later.
