# Measure both runner queues before the map tests

On Dec 30, [92 full PR runs](https://github.com/samcorcos/legatum/issues/3414#issuecomment-8229113079)
spent a median 2.10 minutes executing changes and the later of the two WASM
builds. During busy hours those jobs waited another 4.12 minutes at the median.
The last Mac job then waited 8.73 minutes at the median in those hours.

Compare runs by arrival rate. Follow the later finish at each join and count
creation to start separately from execution. An earlier Mac request can still
wait for a slot, so judge changes by time through ci-ok.
