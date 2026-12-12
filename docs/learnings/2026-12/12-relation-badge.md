# One War/Peace mark on every rival surface (2026-12-12)

The War/Peace/Alliance badge (`.empire-relation`) was written out by hand in the Diplomacy panel and the foreign city card, and its CSS lived in `DiplomacyPanel.css`, so other surfaces (strike targets, tile hover card) had no way to show it and said "At Peace" only in prose. It is now one component, `RelationBadge` in `ui/ringMedallion.tsx`, with its CSS in `ringMedallion.css` (loaded with the emblem itself), and `relationKindOf(view, owner)` in `diplomacy.ts` gives the state for any unit or city owner (barbarians read as War, your own team as none). Use both for any new surface that names a rival.

The `quiet` variant drops the box for use inside a line of text. At 16 px the Peace emblem hides its check sign (`.te.sm`), so the word is what tells Peace from Alliance; keep the word.
