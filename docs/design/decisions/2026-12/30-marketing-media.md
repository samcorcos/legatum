# Marketing media: one ledger, 60 frames a second, videos off git

**Date:** 2026-12-30 (maintainer, [#4417](https://github.com/samcorcos/legatum/issues/4417)).

**Decided by the maintainer:**

- Refresh everything used for marketing. The clips were "really choppy and low fidelity", and "it looks like a prototype, and we are past the stage where it should feel like a prototype."
- Keep one central list of what exists and how each piece is made, because this will be repeated as the game improves. It is `docs/media/README.md`.
- Use Nano Banana for the paintings, and edit a painting after generating it.

**Chosen by the agent:**

- README clips are animated AVIF at 60 frames a second, with a JPEG still for browsers that cannot play it. The same clip as WebP is several times larger at half the frame rate.
- Videos are hosted on Cloudflare R2, not in git or in the website build. The old teaser's address redirects to the new trailer.
- The game and the marketing share one new key art: a Byzantine commander above an army marching on a walled city.
- The full privacy text moved from the README to `docs/privacy.md`. The README keeps a short version.
