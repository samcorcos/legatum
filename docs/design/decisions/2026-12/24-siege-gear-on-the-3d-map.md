# Siege gear stands beside its unit on the 3D map

**Date:** 2026-12-24 · Issues #2353, #2818

**Decision (lead).** A unit that has bought Siege has its gear beside it on the 3D map: ladders, siege tower, catapult,
trebuchet or bombard, the same piece the 2D map draws. The gear is a small solid model with no base of its own and no
owner's rim. It stands to the unit's right, in front of the two units when a hex holds two, and follows a little
behind on a march. It does not join in a blow.

**Why.** The table showed no gear at all, so a player on the 3D map could not see who can break Walls. Both maps must
show the same game.

**What a player may learn from it.** Nothing new. The page sends the piece `siegePropFor` picks for that seat: a
rival's from its public era, never from its technologies. A test compares every seat's gear with that rule and fails
if any other piece is slipped in.

**Cost.** The map's packets go from format 2 to 3, a unit's pose row holds 13 numbers instead of 11, and there is one
more pack, `siege-gear`.
