# 3D map: caravans keep away from fights (2026-12-31, #4465)

**Decision (lead).** No caravan walks to or from a place that is fought over or under attack.

**Which places.** One rule covers fights and sieges, and it holds for the whole turn:

- A hex is closed when this seat saw a fight on it in the turn that just ended.
- A town is closed when it was attacked in that turn, when a fight was seen beside it, or when a military unit at war with
  its owner stands beside it in sight. The core already stops work on Walls by nearly the same rule (`walls_work_blocked`).
- Only what the player can already see counts. A caravan that turns round never gives away a unit in the fog. A War that is
  only queued does not count, and neither does one between empires the player has not met.

**What caravans do.**

- Nobody sets off on a road that leads to, from or through a closed place. Whoever is inside a town stays in.
- Whoever is on the way there turns round on the road in a small loop and walks home. It does not turn on a bridge, in a
  gateway or into another caravan. On a busy road it waits for a gap, and nobody else sets off until it has turned.
- One already at the gate, with no room left to turn, goes in.
- One that has just left the closed place walks on, away from it.
- If the way home is closed too, it waits where it is, and others go round it.
- When the place is quiet again, the next ones come out of the gate as usual.

**Nobody disappears in plain sight.** Before, a road that was cut, or a delivery that took another way, removed everyone on
the old road at once. Now nobody new sets off there, and those on the road finish their trip. If the town they were going to
is razed, they turn round.

**With Map animations off, or reduced motion,** nothing walks, so a closed road is simply empty. Units on that map also step
straight to where the turn leaves them.

**Why not only while the fight plays?** A turn's fights last a few seconds and Skip ends them at once. Caravans would stop
and start several times a turn, and would still stroll up to a besieged town between turns. With a rule for the whole turn,
Skip and the length of the fights change nothing, and caravans never hold up a turn.
