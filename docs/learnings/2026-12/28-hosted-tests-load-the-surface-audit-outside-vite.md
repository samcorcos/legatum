## 2026-12-28: The hosted tests load the surface audit outside Vite, and run it without its imports

- `app/src/test/surfaceAudit.ts` imported `POSE_WIDTH` from `unitPoses.ts`. Every unit test passed, but the `map-3d` jobs found no tests: Playwright loads that file without Vite, and `unitPoses.ts` leads to `icons.ts`, which needs `import.meta.glob`.
- An import that loads isn't enough. `surfaceMonitor.ts` writes the text of `leaks` into the page, where nothing outside its body exists. So the width lives alone in `app/src/map/poseWidth.ts`, and the caller passes it to `leaks`.
- After a change to `surfaceAudit.ts`, `surfaceMonitor.ts` or what they import, run the monitored tests on a 3D build: `cd app && LEGATUM_WEB_MAP=1 npm run e2e:hosted -- mapSurface --grep control`. Without `LEGATUM_WEB_MAP=1` nearly all of them are skipped, and `--list` shows only whether they load. (Refs #3745)
