# 2026-12-31: On the 3D map "Destroyed" waits for the blow that kills (#4577)

**Problem.** When an attacker dies in a melee, the defender strikes him 0.2 seconds after his own blow (#4460). "Destroyed" already showed 0.06
seconds after his own blow, so it told the result 0.14 seconds before he was struck.

**Decision.** 3D map only. The word shows as he starts to fall, 0.06 seconds after the defender's blow. It stays as long as before, so it also
goes up to 0.2 seconds later.

**What stays the same.** The fights of a turn keep their times, and no turn takes longer: the queue still counts from the attacker's own blow. If
another fight follows, the word may still show for those 0.2 seconds as the camera moves on. A defender's fall keeps its times.

**Why.** The player sees the blow first and reads its result after it.
