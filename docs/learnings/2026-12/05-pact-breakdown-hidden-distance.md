# A breakdown can leak what its total hides (2026-12-05)

- The coalition pact figure is public, but a per-member breakdown that sends the exact tiles from each member's nearest city to the target's tells every viewer where unseen cities are. The reach percent only implies a distance between `FULL_REACH` (8) and `NO_REACH` (16); at 8 or less every distance reads 100%, at 16 or more 0%.
- Fix (#904): `PactView::parts` sends `distance` only for a counted member strictly inside that band, sends `reach` 0 for a member that does not count, and says which side has no city (`no_city`) instead of "has no cities" for both cases. The UI names the band ("within 8 tiles", "16 or more tiles away"). Test: moving the target's city inside one band leaves the viewer's breakdown unchanged.
- Gotcha: before adding a breakdown field to a public view, check that it carries no more than the figure it explains (pillar 5 versus hidden information); the server-side view is the place to bin it, not the UI.
- Also: a launch on army points needs two standing members, not two members; the strip now says "two members who can declare War" when one member is under a truce (`rivalWin.ts::pactTwoNote`).
