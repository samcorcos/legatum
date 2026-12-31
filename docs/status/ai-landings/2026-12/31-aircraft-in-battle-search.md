**Live Hard counts aircraft in battle search (#4443, 2026-12-31).**

The projected army total used to stay the same when a plane took damage or was destroyed. Live Hard now compares the core army points of each plane before and after the fight. It counts only planes already in the simulation. Enemy sightings still use the existing estimates for health and experience. When a city falls, its owner loses the planes left there.

In a [turn 140 test position](https://github.com/samcorcos/legatum/issues/4443#issuecomment-8242398886) with a sighted Fighter defending a city, India held its Bomber and sent Infantry instead of bombing the city. Both sets of orders were legal. This shows a decision changed. We did not measure a win-rate change. Fast Hard does not simulate aircraft in battle search.
