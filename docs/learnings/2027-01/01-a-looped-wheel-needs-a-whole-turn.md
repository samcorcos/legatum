# A wheel in a looped clip needs a whole turn, even when half a turn looks the same

2027-01-01, #4757. The renderer blends every row of a clip with the next one, and the last row with the first (`Clip::at`). A wheel with two battens looks the same after half a turn, so a loop of half a turn seems enough. But the last blend then goes from nearly 180° straight back to 0° through a flattened wheel. End the loop only after whole turns, and pick the wheel's size so that this fits the stride (`tools/art/caravans/scholar.py`, deleted in #5353; see commit `999beb8c4c`).
