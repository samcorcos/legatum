# 3D map: caravans keep away from fights (2026-12-31, #4465)

**Decision (lead).** No caravan walks to or from a place that is fought over or under attack.

**Which places.** One rule covers fights and sieges, and it holds for the whole turn:

- A hex is closed when this seat saw a fight on it in the turn that just ended.
- A town is closed when it was attacked in that turn, when a fight was seen beside it, or when a military unit at war with
  its owner stands beside it in sight. The core already stops work on Walls by nearly the same rule (`walls_work_blocked`).
- Only what the player can already see counts. A caravan that waits never gives away a unit in the fog. A War that is
  only queued does not count, and neither does one between empires the player has not met.

**What caravans do.**

- Nobody sets off on a road that leads to, from or through a closed place. Whoever is inside a town stays in.
- Whoever is on the way there pulls over to the side of the road and waits. It does not stop on a bridge or in a gateway.
  Others on the same road go by in their own lane. Each has a place of its own, and the first on the road chooses first.
- When a road is so full that no place is left before the closed hex, one stops about where it is, even close to another. It
  does not go in.
- Only one already at the gate, with no room left to stop before it, goes in.
- One that has just left the closed place walks on, away from it.
- When the place is quiet again, those who waited go on as soon as there is a gap, and the next ones come out of the gate.

**Nobody disappears in plain sight.** Before, a road that was cut, or a delivery that took another way, removed everyone on
the old road at once. Now nobody new sets off there, and those on the road finish their trip. If the town they were going to
is razed, they wait while its hex is closed. Then they go on and fade out where it stood, as at the end of any road without a
town.

**With Map animations off, or reduced motion,** nobody walks. Those on a closed road stand still, as on every other road, and
a road that goods no longer take is empty at once.

**Drawing time.** One that stands asks for no frames, so a long siege costs nothing. **An earlier turn** starts with its own
traffic: nobody from the later turn stays on the road.

**Why not only while the fight plays?** A turn's fights last a few seconds and Skip ends them at once. Caravans would stop
and start several times a turn, and would still stroll up to a besieged town between turns. With a rule for the whole turn,
Skip and the length of the fights change nothing, and caravans never hold up a turn.

**Rejected: turning round and going home.** It was built and it worked: a loop on the road, then the same way back. But a
caravan needs a gap in the traffic, a road clear of bridges and gateways, and a hold on everyone else until it has turned.
That took about 400 lines, for wagons a few pixels wide. Waiting says the same thing to the player in about 160.
