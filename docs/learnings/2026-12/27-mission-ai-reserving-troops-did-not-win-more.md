# Holding troops back from missions did not make the AI win more

2026-12-27, #3430. Hard played three versions of its mission play, 400 paired seeds each against empires that ignore missions (`ai-bench.yml`, six players, seeds from 353000).

| Version | Wins, playing to ignoring | Paired lead per seed |
| --- | --- | --- |
| 1: first complete version | 416 to 329 | 0.217 ± 0.121 |
| 2: raids, veterans and training priced in | 402 to 350 | 0.130 ± 0.118 |
| 3: sieges and threatened cities reserve troops first; missions it can't finish are priced out | 404 to 338 | 0.165 ± 0.111 |

The versions can't be told apart: the paired differences between them are at most 0.09, with an error of ±0.16.

They differ in how a game goes when all six play missions (seeds from 343000). Version 3 finished fewer missions (chapter 2: 36% against 51%; chapter 3: 6% against 11%), took longer (median win on turn 281 against 255) and won by capitals twice as often as version 1 (132 games against 64). It was meant to fix Rome's Colonia and troops posted abroad, and both got worse. So version 2 stayed, with version 3's guards against dividing by zero.

- Judge mission play on two runs: a split against empires that ignore missions (does it win?), and all six playing (does a game go as designed?). Either one alone misleads.
- In a split, more than a third of games reach the turn limit, because half the table has no missions to score. Don't read game length from it.
- Still open: Hard almost never finishes Rome's "The colony at Colchester" or a chapter 4 mission that needs troops abroad.
