# 3D map: caravans keep away from fights (2026-12-31, #4465)

**Decision (maintainer, 2026-12-31).** Caravans do not wait for a fight to end. "They could either turn around and go back
home or go to the nearest friendly city ... It doesn't need to actually change anything about trade ... the animation should
just go to completion ... if the city is under attack, they just, like, turn around or divert and go to the nearest friendly
city."

**Which places.** One rule covers fights and sieges, and it holds for the whole turn:

- A hex is closed when this seat saw a fight on it in the turn that just ended.
- A town is closed when it was attacked in that turn, when a fight was seen beside it, or when a military unit at war with
  its owner stands beside it in sight. The core already stops work on Walls by nearly the same rule (`walls_work_blocked`).
- Only what the player can already see counts. A caravan that turns round never gives away a unit in the fog. A War that is
  only queued does not count, and neither does one between empires the player has not met.

**What caravans do.**

- Nobody sets off on a road that leads to, from or through a closed place. Whoever is hidden in a closed town as the fight
  begins stays in, and so does one in an open town with the closed place ahead. So nobody drives out of a burning town
  later on, however far out its gates stand.
- Whoever is on the way there goes to the nearest open town on its own road that it can reach without crossing a closed hex.
  If that town is ahead, it drives on and its trip ends there. If it is behind, the caravan turns round. With no such town
  it goes back to the sender's town, even if that is under attack too.
- It turns in a loop on open road, at its usual pace: never on a bridge or in a gateway, and only where nobody is in the way.
  Until there is room it drives on. At the last place before the closed hex it turns whoever is in the way, and may touch
  another. It then goes home at the pace, usual or slower, that touches the fewest. Nobody is held up for it.
- Everyone at the last place turns in the same frame, so that a slow frame makes nobody miss it. Of those with time left one
  looks for room in each frame, so that a closing town never costs a frame, and they turn at slightly different moments.
- One too close to the closed place to turn goes in. One that is on a battlefield already drives on and out of it, and one
  that has just left a closed town drives on, away from it.
- When the place is quiet again, those going back finish that trip, and new ones set off.
- One that turned round does not turn a second time.

**Nobody disappears in plain sight.** Before, a road that was cut, or a delivery that took another way, removed everyone on
the old road at once. Now nobody new sets off or comes out of a town there, and those who show finish their trip. If the town they were going to
is razed, they turn round while its hex is closed. After that they go on and fade out where it stood.

**With Map animations off, or reduced motion,** nobody walks, so a closed road is as empty as a road without goods.

**An earlier turn** starts with its own traffic: nobody from the later turn stays on the road.

**Trade does not change.** Only the picture does.

**Rejected: waiting at the side of the road.** It was built. Real traders would head for safety, not stand beside a battle.

**Rejected: roads outside the caravan's own path.** That needs a road search for a detail a few pixels wide.
