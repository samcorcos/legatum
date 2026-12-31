# An empire can be alive with no city under its control (Refs #4166)

2026-12-30. The hosted online 3D tests for "a guest loses its last city" failed on #4169. They play seed 9012 to the
turn before the guest is eliminated, then expected one city with `owner === 1`. Under Limited wars that turn's position
is different: the last city was captured the turn before, so `owner` is the army holding it and `occupied_from` is the
guest. The guest is still alive. It is eliminated a turn later, when the occupier imposes a Peace that takes the city.

A test that needs "this empire's cities" must use the legal owner, `occupied_from ?? owner`. These five tests run only
in CI's `map-3d` job, because they need a build for the local relay. A rule change to capture or elimination needs them
run by hand before the pull request is updated.
