# Traffic on the 3D map: book the whole trip, don't wait on the road

2026-12-28, #3681. The caravans first waited behind each other. Each fix (who goes first at a merge, patience, giving way at a
busy town) passed its own hand-made test and left jams or starved towns on other maps: 400 random road networks showed 4 to 86
stuck, depending on the rules. Since everyone moves at a steady pace, `crates/render/src/board/caravans.rs` now works out once
for each pair of roads which gaps between departures would bring two together, and books the first departure that is clear.
Nobody ever stops, so nothing can jam. The test `on_any_roads_all_goods_arrive` keeps a set of random networks; test moving
things on random maps before hand-made ones.
