**The AI fetches a captured Settler it can see nearby (#4470, 2026-12-31, on for every difficulty).**

A short routine (`barbarians.rs::fetch_captives`) looks for visible, unguarded Settlers held by barbarians within 8 tiles of a city, on a camp or not. It runs after home defence and sieges and before the campaign gathers loose soldiers. The nearest spare unit steps in if it can this turn, otherwise it moves beside the captive by a safe route. The captive's tile must be out of enemy reach. Units already ordered this turn, committed to a campaign or operation, or standing in a city are never sent.

Same 128 six-player Hard games (seeds 7201 to 7328, on master 36b9ce9a26), without and with the change. A chance means a healthy unit in the field within 6 tiles could safely have gone:

| | Without | With |
|---|---:|---:|
| Captives with a chance | 64 | 60 |
| Freed within 5 turns of the first chance | 7 | 26 |
| Freed by the end | 38 | 49 |
| Turns with a chance not taken | 693 | 169 |
| Left like that 10 turns in a row | 14 | 0 |

Counting captives nobody could safely reach, 72 of 127 and 92 of 130 were freed. A captive still waits while every unit near it has another job.

[Head-to-head](https://github.com/samcorcos/legatum/actions/runs/52891962591), 1,600 paired games: seats with the change won 1,597 of 9,600, seats without it 1,603. Of the 49 games that changed sides, 23 went to the side with the change (p = 0.78). That is no measurable gain or loss in strength. An earlier version, which ran the routine last, measured 1,607 to 1,592 ([run](https://github.com/samcorcos/legatum/actions/runs/52881172466)). `human_bench.py`: `Gate: PASS` in all three parts, and no pooled result moved.
