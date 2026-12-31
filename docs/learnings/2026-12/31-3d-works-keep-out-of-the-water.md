## 2026-12-31: a 3D land work keeps out of the water before it makes room for a town

- Cause (#4496): a land work turns to whichever of six ways covers the fewest squares of road, river and room for a town next
  door. That room was the largest size any city can reach, 60 units, so almost the whole near half of the hex counted. An Oil
  Well with a town of 4 people to its east turned west, onto the bridge.
- Now `works.rs::Feet::turn` first counts what is there today: river, sea, a bridge's ramps, and the town at its present size.
  Roads and room for the town to grow decide between turns that are equal on that.
- The choice came from a model outside the repo: 5,082 made-up layouts of roads, rivers and works beside one town, all weighted
  the same. They compare the rules and don't say how often this happens in games. With a small town 0.3% of works touch water or a
  bridge; before, 52% did. Beside a large city (44 units) more than four squares are wet in 14% instead of 32%. Water first in
  every case was turned down: about a third of a work then lay under the houses of the largest cities.
- A growing town can turn a neighbouring work when that would overlap the town where it stands. If no work turns, growth leaves
  the ground's height and the bridges unchanged.
- Limit: beside a large city no turn may be clear. On the ticket's tile with 14 people next door, every turn leaves the well in the
  water or on the bridge, or among the houses. The rule then keeps the least overlap, and the pit still touches the bridge. A work can
  only turn: to move it off its hex's middle, `ground.wgsl` would have to move its worn ground too.
