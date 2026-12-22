# Some rival technologies can be told from a public number (2026-12-22)

A client that reads `view.research.known` for a unit it does not own is reading the viewer's technologies. That made a rival's
unit on a road show the viewer's Railways bonus (#2415), and `can_embark_coast(owner)` is likewise always false for a rival, so
its unit on the Coast lost its extra move.

- Another empire's technologies are hidden, but `TechOption::known_by` (how many other living empires know one) is public.
  Nobody or everybody knowing it settles the question; otherwise show the sure figure and say what would change it.
- Only an embarked unit can stand on Coast, so that bonus needs no technology check.
- `known_by` leaves out a faction that skipped the technology. No faction skips Railways.
