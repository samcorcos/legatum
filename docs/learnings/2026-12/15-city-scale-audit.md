# Compare the buildings inside the wall ring (#1474)

`cityDrawScale` gives every numbered layout the same footprint as the base painting. A single crowded painting needs a local fix. Increasing its tier's scale would also enlarge the layouts that already fit.

To compare the layouts in the live map, start with the scene in `app/e2e/map-scale-shots.spec.ts`. Use an inland site with no coast or mountain in the first ring. Otherwise `placeCity` can quietly substitute the smaller tier. Keep the same nearby Great Library and forest Lumber Mill, and switch Walls off and on. Compare at 0.9× and 1.8× in 1000×600 and 1440×900 viewports.

Set population to 10 for City and 15 for Metropolis. Set the owner's era to 1 (Classical reference), 2 (Medieval), 4 (Industrial) or 5 (Machine). IDs 30, 31 and 32 select the base, v2 and v3 layouts where all three exist. Machine City has one layout. Compare the roof shapes and the size of the doors beside the wall bastions before looking at the skyline.
