# 2026-11-29: Unit introduction films need separate transport and transition checks

Refs #500.

UnitIntro selects `unit/<id>` through the manifest. Tests use actual manifest URLs and dispatch the media ended event to verify the held card, Continue focus and the Escape guard. These are transition tests, not media decoding or network-delivery evidence: do not report a mocked ended event as a watched film. The card layout tour requests reduced motion so adding a film cannot invalidate its card-only assumptions.

A film's visibility needs its own assertion. A film can play (time advances, music ducks, Skip has focus) while drawn inside a zero-height container, so tests must check that the video and Skip are on screen with a non-zero size.
