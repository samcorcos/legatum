# The Ancient era can last 60 turns

**Date:** 2027-01-02 (maintainer). Changes [every era lasts about 30 turns](01-eras-of-thirty-turns.md).

**Decision, in his words:** "the ancient era can be 60 turns, and we should target 30 for all the others. Mostly just because there's a lot of random exploration. It has in the past felt far too short when it was less than 60 turns. So, I actually think we're pretty much on target here."

**What the 60 counts.** He was looking at a game in which the Classical Age was announced on turn 59. The pace tables in [the arc of history](../../arc-of-history.md#the-pace-of-a-game) measure the gap between the median technologies of two eras, which for Ancient is about 28 turns. Both describe the same pace.

**What follows (the agent's reading).** No cost, calendar or tool changes. `tools/games/era_pace.py` keeps its band for every era, because its Ancient number already fits the pace he approved. Raising Ancient costs until that number reads 60 would roughly double the era.
