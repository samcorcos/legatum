## 2026-12-31: An offset in the march shows only where it starts and stops (#4462)

- **On the way it costs nothing.** A constant offset in the clip leaves the speed of every foot over the stone as it was.
- **At both ends the feet have to travel further.** The renderer blends the march with the standing
  pose over the first and last quarter of a hex for a foot soldier, and an eighth for a Settler or a horse. Fastest foot there, in map
  units per frame at 60 frames a second, by how many rounds ahead the unit is:

  | | 0 | 1/8 | 1/4 | 1/2 |
  | --- | --- | --- | --- | --- |
  | Spearman | 1.2 | 1.6 | 1.1 | 1.2 |
  | Settler | 2.0 | 2.5 | 4.2 | 4.9 |
  | Cavalry | 3.0 | 2.4 | 3.2 | 4.9 |
  | Horseman | 2.6 | 1.9 | 2.0 | 1.7 |

  A foot soldier's feet look the same again after half a round, so 1/2 is no offset at all for him. Others stay within a quarter (`march::apart`).
- **A blow that cuts the march short sets the foot soldier's limit.** His foot then moves up to 3.6 px per frame at 30 frames a second without an
  offset and 5.0 with 5/32 of a round, over all 22 foot soldiers. The test allows 5, so `march::apart` leaves out 1/8 to 3/16.
- **Two poses far apart mix into a smaller foot.** A Cavalry horse's hooves keep 0.78 of their volume in that blend without an offset, 0.74 within a
  quarter of a round and 0.32 near half. A Settler's foot keeps 0.86 instead of 0.97, for about 60 ms at each end.
- **A new walk needs the same check.** `a_man_whose_feet_pass_under_him_stays_whole` tries several offsets, also when a blow cuts the march short.
