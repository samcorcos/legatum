# Guns true to scale on a round stand (2026-12-28, #3745)

- **A real field gun is mostly trail.** Built to published sizes, the Howitzer and the Artillery came out much slighter than the old invented ones, because barrel and trail
  together are five to six metres and the stand has to hold them. Raising the barrel to an angle the gun really fired at (38 and 40 degrees) and opening split trails wide won back
  the bold outline. No part had to be made too thick.
- **Measure the finest model in the build.** `guns-parts.json` holds each size with its source, and `Gun.measure` stops the build when one is more than 5% off. It caught a trail
  0.3 m short that no picture had shown.
- **A gun that loses a wheel tips about the line from its other wheel to its tail,** not about its own length. Turned about its length, the tail sinks into the stone.
- **A hand that closes round a shaft can be mirrored** to give the other hand the same grip. Hang both on the shaft, turn each about it until the wrist points at the elbow, and work out
  the arms last. Then no hand slides, whatever the body does.
- **`T.lathe` wants its outline from low to high** (or from the rim to the tip). The other way round the faces point inwards and draw black.
