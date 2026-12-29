# 3D towns: packs made to fill one circle had houses of different sizes (2026-12-28)

Every town pack was modelled to fill the same circle. A pack with more houses therefore had smaller ones: about 4.1 high in the
Ancient town and 2.3 in the Classical city. Growing the whole pack with the population (0.9 to 1.32) hid little of that.

- Scale a town by its ordinary house, not by its outline. `board/plan.rs::scale` measures the median house of each look, and
  `houses_are_one_size_in_every_town_and_a_larger_town_has_more_of_them` holds it.
- Room for a wider town comes from what stands next door. A road through a neighbouring hex keeps about 52 units from the city's
  middle, which caps the reach at 51. A single unit in the middle of the next hex stands 62.4 from the city's. Over 30 hexes and 4
  ages, the Walls of the largest cities came 24 from that hex's middle at the median and 18.5 at the nearest: they never reached
  the base of a single foot soldier (10.8), and that of a single tank (20) on 2 to 3 sides in 100. With Walls 14% wider it was 63.
  Two units that share the next hex stand off its middle, by about 18 at zoom 1, so the near one can touch the Walls in either case.
- Judge towns of different sizes in one picture. Each looked right alone.
