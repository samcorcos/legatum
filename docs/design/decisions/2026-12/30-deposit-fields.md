# Late strategic deposits on generated maps

[Issue #4161](https://github.com/samcorcos/legatum/issues/4161) follows the
[map principles](../../principles-of-the-map.md) and the ruling on #196.
On 200 Standard maps, 95% of starts had Oil within eight tiles. Regrouping
the same deposits into two fields reduced that to 40%. Three fields gave
46% in that prototype. The final generator keeps fields on the mainland
and favours sites within nine tiles of two different teams. With those
constraints, [65.6% of Standard starts had Oil within eight tiles](https://github.com/samcorcos/legatum/issues/4161#issuecomment-8206993023).

Use two fields of each late resource on Small and three on Standard and
Large. Keep each field reachable by land. Favour sites that several empires
can reach and separate the fields so one settlement rarely controls several
resources. Keep the opening guarantees, deposit yields and separate Colonies
frontier. Higher Silicon yields remain a separate question in #3766.

In [1,000 paired games](https://github.com/samcorcos/legatum/pull/4175#issuecomment-8207335249),
leases increased but wars with captures of deposit cities fell from 6,329
to 4,350. Starts far from Oil still won 19.7% of their games. Defenders
without Oil or supplied Fighters lost fewer cities after Bomber strikes,
so Fighter requirements stay the same. Switzerland rose from 22.5% to
31.0% wins and the faction gap widened. [#4193](https://github.com/samcorcos/legatum/issues/4193)
tracks that risk.

Only new maps use this placement. Existing scenario maps keep their deposits.
The usual rules version check still applies to saves.
