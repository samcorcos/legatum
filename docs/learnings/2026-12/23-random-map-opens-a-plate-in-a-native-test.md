## 2026-12-23: A native online test failed 1 run in 40 when a natural wonder was in sight

`an_automated_city_chooses_its_build_at_ready` hosts a new game, whose map seed comes from the clock. When a natural wonder lay near the guest, "Natural wonder discovered" was still up when the test asked to open its city, and no page opens under a plate, so `economy.city` was null (4 of 160 runs; none of 558 after the fix).

A native test on a random map must close the plates first (`dismiss_moment` until `moment` is null), as a player does, or host a staged save (`staged_online`).
