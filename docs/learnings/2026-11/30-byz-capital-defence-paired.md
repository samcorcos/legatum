# 2026-11-30: Byzantium's existential capital defence guards more, saves nothing, costs cities

Refs #482. Written by Devin (Cognition; agent: devin).

`byz_capital_existential=1` was played against the built-in genes on rules 70 (engine
`2d878ea2`): 300 primary and 300 held-out public seeds, six scripted Hard seats, Byzantium in the
measured seat and the only seat running the gene. Data, scripts and every table are in
`docs/sim-results/ai-quality/byz-capital-defence/`.

- The gene does what it says at the capital: +0.53 and +0.59 guards per turn holding it, and a
  wall tier +0.52 and +0.62 higher at turn 150 (primary, held-out; all intervals exclude 0).
- The capital was lost in 187 against 208 of 300 games (off, on) in the primary block and 204
  against 199 in the held-out block. The primary difference (+7.0 points, +1.3 to +12.7) did not
  repeat (-1.7, -7.3 to +4.0).
- Byzantium ended with fewer cities (-1.22 and -0.62), fewer cities captured, fewer surviving cities of its own founding (counted whoever owns them now, not founding events), and a
  lower VP share (-4.3 and -2.7 points); every one of those intervals excludes 0 in both blocks.
  Wins went 50 to 30 and 44 to 33.

All seats were scripted Hard, the Heir refuge rule was still in force (#487 has not landed), and
nothing here replays the recorded Rome game. The runs do not record which order the gene changed.
This is not the designer-seat gate and does not validate later rules versions. The gene stays 0.
