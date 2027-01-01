# A transport follows the unit it carries (#4729)

A Tank used to cross water in the same rowing boat as a Spearman. On the 3D map the passenger's own unlock technology now chooses the hull. A player can already see that unit kind. Its owner's research, faction and current era have no say. Aircraft keep flying. The badge still identifies the passenger.

- Ancient through Medieval units keep the existing cutter.
- Renaissance and Industrial units take a wooden coastal cargo boat with a single mast, a hoy. The [National Maritime Museum's 1730 model](https://prints.rmg.co.uk/products/a-passenger-or-cargo-vessel-hoy-1730-d4070-1) shows its deck and cargo hatch.
- From the Machine Age, which includes the Early Tank, use a broad steel landing craft with a ramp and an open vehicle deck. The [US Navy account of mechanized landing craft](https://www.history.navy.mil/research/library/online-reading-room/title-list-alphabetically/b/beans-bullets-black-oil.html) describes the steel hull and ramp. This shape represents several eras.

The game has no separate warship unit. Neither transport carries guns. The raised ramp points along the direction of travel. At departure the steering position sits to one side of the stern so the tank has a clear path during the handover. On arrival the bow faces the beach. The animation uses the existing fade and does not lower the ramp.

## Expected cost

When a seat knows water, request one pack per transport design among the land units in its view. This prepares for a march that starts on land. The page can still paint the unit until the pack arrives. Without known water there is no transport request.

The three levels share one pack per craft. The hoy has 3,702 / 2,214 / 1,794 triangles and the landing craft 2,026 / 1,146 / 1,006, including the hidden base. The cutter has 6,498 / 2,376 / 1,184. The new packs total 328 and 270 kB respectively before compression, about 139 and 94 kB with each file gzipped. Expect one batch per visible design and detail level per pass, up to two extra batches per level per pass when all three designs share a view. Foam still takes one draw. Its instance gains four bytes. These estimates predict cost before drawing.
