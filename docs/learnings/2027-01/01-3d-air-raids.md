# Checking aircraft in the 3D view (2027-01-01, #4935)

The ground hex can be below the window while the aircraft above it are in
view. Check the aircraft's projected position at the exchange before fitting a
caption. Checking the fitted rectangle alone can leave a result over empty land.

The turn 234 tank replay has three bombers from two bases and a nearby
interception. Check the entire pass with the renderer's lens at 1000×600.
The last bomber used to enter above the window even when its centre was
inside at release. The mesh and the bomb effect also need the same height
after a zoom, or the bomb starts in empty air.
