# Rebuilding the six older towns (2027-01-01, #4793)

The last step of the original build still works on the whole towns in #3238.
Cutting them with `tools/art/town_lots.py` reproduces every mesh. The only later
edit was to mark Classical city lots `town-04` and `town-23` as `late` (#3674).
Run `python3 tools/art/tabletop/towns/packs.py --verify` to check all seven packs, including the wall works, after `ramparts.py` builds the Classical gates and construction models (#5060).

Changing the size or number of models in these packs would not set the size
or number of houses on the map. In `crates/render/src/board/plan.rs`, `scale`
normalizes the median building volume and `filled` can place a house repeatedly
until it fills the available area. Change the layout for that work.

For #4454, run `forum.py` through the same recipe. It needs the smaller Classical town for planting and runs after the wall works sample the original city paint.
