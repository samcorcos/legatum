# Six players and Normal AI for every improvement loop

On 2027-01-01 the maintainer extended the [six-player benchmark decision](../2026-12/29-six-player-random-benchmarks.md) to all improvement loops. Until the maintainer says otherwise, use six players in total and set every AI to Normal, formerly called Hard. This keeps discovery games, playtests, replay experiments and confirmation runs on the same settings.

Count human players among the six. In diplomacy a pair of human allies faces four Normal AIs. For all-AI benchmarks keep the existing random draw from the full faction roster. The [shared loop instructions](../../../ops/loops/README.md#shared-measurement-and-anti-waste-rules) give the simulator and workflow settings.

This changes which games the loops run. Game setup options, historical records and required regression checks stay in place.

See [#4966](https://github.com/samcorcos/legatum/issues/4966).
