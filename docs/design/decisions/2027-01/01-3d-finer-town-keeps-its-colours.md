# A town keeps its colours as its finer model comes in (#5104, 2027-01-01)

**Decision.** When the view nears a town on the 3D map, the finer model shows more detail in the colours of the lighter one. The
colours at play zoom are the reference, and the finer model is the one that changes. This holds for every finer town to come.

**Why.** The user asked for detail that arrives with no visible switch. A walled Ancient town turned from pale stone to red-brown as
its finer model took over. Play zoom is where a town is seen most, and its colours there were already liked.

**How it is kept.** The finer Walls read their colours from the lighter ones, and a test in `crates/render/src/board/close.rs` compares
Walls, temple and houses of the two packs with each other. No colour is fixed in the test, so the Walls may still get another colour
(#5060). Ground between the houses still turns from grass to trodden earth as the view nears.
