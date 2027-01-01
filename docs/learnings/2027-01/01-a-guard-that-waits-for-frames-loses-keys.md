# A guard that waits for frames loses keys on a slow screen

2027-01-01, #5068. After an offer was answered, Return sometimes did nothing.

`app/src/negotiation/guard.ts` stops the later clicks of a double click from landing on what stands behind a closed table. It ignored every press until two frames had been drawn. On the 3D map the second frame can take over 300 ms, so it also ignored a new press of Return made in that time. A tour at 1000x600 failed this way in one of its two runs. A probe on the 2D map showed it was there with the Empire view off too.

Now a new press of Return that goes to the map works at once. Held keys, and Return on a button, still wait. Ending the turn keeps its own wait of 250 ms, and says so.

For the next guard: tell one press from another by when it began and what it is aimed at. Time counted in frames has no upper limit.
