# 2026-12-25: a deployed `dist/assets` also holds older builds' files

- The web deploy's smoke test (`app/e2e-hosted/`) runs after `carry-assets.mjs` has added files from earlier deploys (used in the last 3 days, or needed by kept `v/<id>/` builds). A test that lists `dist/assets` therefore sees chunks this build didn't make. "The site holds the 3D map only when it was built with it" failed that way on the first deploy to finish after #2964, because older builds have a `mapSurface-*.js` (#3104).
- Pull request CI does not run this spec (`deploy-web.yml` does), and its build carries no older files. To reproduce, build, then copy a chunk from an older build into `dist/assets`.
- To check what this build ships, follow the references from `dist/index.html` (`refsIn` in `tools/release/check-dist-refs-lib.mjs`), or check before the carry step, as `scripts/build-web.sh` does.
