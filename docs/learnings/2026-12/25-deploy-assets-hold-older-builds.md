# 2026-12-25: a deployed `dist/assets` also holds older builds' files

- The web deploy's smoke test (`app/e2e-hosted/`) runs after `carry-assets.mjs` has added the files that kept builds need. A test that lists `dist/assets` therefore sees chunks this build didn't make. "The site holds the 3D map only when it was built with it" failed that way on every deploy after #2964, because older builds have a `mapSurface-*.js` (#3104).
- Pull request CI carries nothing, so it stays green. To reproduce, build, then copy a chunk from an older build into `dist/assets`.
- To check what this build ships, follow the references from `dist/index.html` (`refsIn` in `tools/release/check-dist-refs-lib.mjs`), or check before the carry step, as `scripts/build-web.sh` does.
