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

## Keep the current models (2026-12-28, issue #3519)

**Decision (Sam).** Keep the current siege models and close draft #3524 unmerged. This covers only these five models.
No further work on them is planned. Sam gave no separate reason, and this is not a permanent ban.

**What the tests found (not Sam's words).** #3524 tried two rounds of new shapes and paint. In blind naming tests at
normal zoom (1.25x), with 15 views per set, neither round nor the current models got one clear correct name. The second
round had more contrast but was not named more reliably. Each set had one viewer, so the tests are small and do not
prove why the pieces are hard to name.

**What the agents advised.** The [design review](https://github.com/samcorcos/legatum/issues/3519#issuecomment-8136573704)
recommended stopping, and lists what new evidence would justify another look.
