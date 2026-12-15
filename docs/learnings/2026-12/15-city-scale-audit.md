# Compare the buildings inside the wall ring (#1474)

`cityDrawScale` gives every numbered layout the same footprint as the base painting. A single crowded painting needs a local fix. Increasing its tier's scale would also enlarge the layouts that already fit.

To compare the layouts in the live map, start with the scene in `app/e2e/map-scale-shots.spec.ts`. Use an inland site with no coast or mountain in the first ring. Otherwise `placeCity` can quietly substitute the smaller tier. Keep the same nearby Great Library and forest Lumber Mill, and switch Walls off and on. Compare at 0.9× and 1.8× in 1000×600 and 1440×900 viewports.

Set population to 10 for City and 15 for Metropolis. Set the owner's public era to 2 (Classical reference), 3 (Medieval), 5 (Industrial) or 6 (Machine). The renderer subtracts one before looking up the sprite. IDs 30, 31 and 32 select the base, v2 and v3 layouts where all three exist. Machine City has one layout. Compare the roof shapes and the size of the doors beside the wall bastions before looking at the skyline.

## Findings on 1d995b9a

Chromium showed the same differences at both viewport sizes. At 0.9× the useful test was whether the main structures could be picked out without zooming. At 1.8× the gate and individual roof lines made the cause clearer.

- **Medieval Metropolis, all three layouts.** Each painting already has a stone perimeter with towers and a gate. Adding level I Walls puts a second gate directly in front of it. The Classical reference has an open edge. Remove the baked-in ring on all three, keeping the cathedral on the base, the castle on v2 and the square on v3. The small roofs on v2 and v3 also merge into a band at 0.9×.
- **Industrial City.** On the base, a low row of factory roofs runs across the front and the fine central tower gets lost against the roof lines. Simplify this painting first. Keep v2's factory and boulevard and v3's tree court and mill. Both have clear space between the large buildings.
- **Machine City.** The two towers and arched train hall remain distinct at 0.9×. The small buildings at the left are dense, but the skyline and station are easy to identify even with Walls. Keep this layout.

Some close views captured a partial rear wall immediately after toggling Walls off in the test scene. Check the master paintings separately before attributing a wall to the artwork. All three Medieval Metropolis PNGs contain the front curtain wall and gate even without any overlay.
