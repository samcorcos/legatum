# Each empire joined by trade road makes a technology 20% cheaper

**Date:** 2027-01-01 (maintainer; [#5021](https://github.com/samcorcos/legatum/issues/5021))

**Decision:** An empire that knows a technology and is joined to you by an open trade road makes it 20% cheaper, not 10%. The most roads can take off stays 50%, and Education's further 5% stays. So one empire takes off 20%, two take off 40%, and three or more take off 50%.

**Why:** Needing a road ([decision](../2026-12/31-technology-spreads-by-road.md)) cut the average discount on technologies another empire already has from about 22% to 7% around turn 150. That discount is the fair help for empires that are behind: it "raises the floor" and doesn't slow the leader ([decision](../2026-12/31-help-those-behind-never-penalize-the-leader.md)). 20% gives part of it back and still needs a road. We recommended it and the maintainer agreed: "sure we can do 20%".

**What it doesn't do:** an empire with no open trade road still gets nothing. That includes everyone before the first roads (turn 74 at the earliest in the saved positions we counted) and anyone alone on an island.

**Not measured:** no games were simulated, because balance simulations are paused.
