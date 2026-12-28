# Haiku cites the wrong section when sections are numbered

28 December 2026, the command bar's typed questions (`infra/ask`). The Worker refuses a number that the cited sources do not hold.
"How do I get a Settler?" was refused in 24 of 40 tries although every answer was right: Claude listed `guide13` or left the
section out when the cost stands in `guide14`.

- Ids made from the section titles fixed the wrong citations (0 to 1 refused in 20), but Claude then made ids up or put
  brackets around them (5 to 8 refused in 96).
- Listing the real ids as an enum in the reply's schema stopped that. Both together: 1 refused in 232, against 28 before.

One passing run of the question set hid this. When a reply can be refused, ask the likely questions 20 times each.
