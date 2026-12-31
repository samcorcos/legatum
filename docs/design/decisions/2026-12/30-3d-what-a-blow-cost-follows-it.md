## 2026-12-30: On the 3D map, what a blow cost the attacker shows as he is struck back (Refs #3745)

**Problem.** The attacker's own loss appeared in the same moment as the damage he did, so two numbers asked to be read at once. Once defenders
struck back (#4460), his number also came 200 ms before the blow that caused it, and before his health bar dropped.

**Decision.** 3D map only. The number of what a blow cost him appears in the moment the defender strikes him back for that blow, normally together with
the drop of his health bar.

- That is 200 ms after his own blow, or the same moment if the defender falls to it.
- If another enemy strikes him in the same round, his bar drops at once with that blow, so that it never rises again (#4460). His number still waits
  for the defender's blow, so it comes up to 200 ms after the bar.
- A unit shows one number a turn: what the first event that hurt it cost. If something hurt him before this blow, that number shows, at its own time.
- It is the same for a player who sees him for the first time this turn.
- Where nobody is seen to strike him, as in an attack on a city, it comes with his own blow.

The length of the playback does not change.

A health bar starts to drop by at least a point in the frame of the blow, not a frame or two later, for both sides.

**Judged.** Before defenders struck back, films compared the number with the blow and 200 ms after it, sides hidden, in a kill and in a fight both
survive. In the first round the judges disagreed. In one repeat with fresh judges and swapped sides, both preferred the later number. Over both
rounds three of four judges preferred it, and one preferred the old timing. The films did not show the defender's blow.

**Why.** The player sees what caused each number. In the recorded turns, seen from every seat, 148 melee blows cost a surviving attacker health. His
number waits for the defender's blow in 39 and comes with his own blow in 85, mostly because the defender falls to it. In 24 something else had
hurt him first and that number shows.
