# Mission cards lead with their history on tall screens (2027-01-02)

Refs [#5330](https://github.com/samcorcos/legatum/issues/5330).

**Problem (maintainer).** Mission cards read like buttons on a checklist because the historical story sat at the very bottom of the card below the deeds.

**Change (following [Claude Opus 5.6's design review](https://github.com/samcorcos/legatum/issues/5329#issuecomment-8298096327), posted on #5329 before the RFC moved to #5330):**

- On tall mission cards (`> 730px` container height, such as 1440×900), `text.history` sits directly under `why` and above the prize in a distinct framed italic style, with the card painting capped to `220px` high (`width: 100%`) at `800px–999px` viewports and full `3:2` at `>= 1000px` viewports so "What to do" and the full first deed stay visible above the fold even with a two-line blocked footer.
- On shorter mission cards (`max-height: 730px`, such as 1000×600 and 1280×720), a container query placed after the base `.ms-history` rule moves `text.history` below the deeds (`order: 1`, top hairline only, no left bar) so "What to do" and the first deed still appear without scrolling. The card painting keeps its separate `max-height: 560px` hide rule.
- The mission film pilot (`missions/mongols-2-2`) ships in a follow-up pull request once Google Flow is signed in, so no unbacked film hook merges without its film.
