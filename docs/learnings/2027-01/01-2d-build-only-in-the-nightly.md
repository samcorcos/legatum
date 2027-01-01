# 2027-01-01: pull request checks never build the site without the 3D map (#5119)

- #5202 passed every check, yet stopped the site build in the nightly browser tests: "the site holds 1 files of the 3D map; expected 0". Pull request checks and live deploys set `LEGATUM_WEB_MAP=1`. The nightly and a plain `scripts/build-web.sh` don't.
- Code that loads the 3D map checks `import.meta.env.VITE_LEGATUM_MAP_PREVIEW` in the same function as its `import()`. With the check in a helper function, the bundler kept the import.
- After changing how the 3D map loads, run `scripts/build-web.sh` once without `LEGATUM_WEB_MAP`.
