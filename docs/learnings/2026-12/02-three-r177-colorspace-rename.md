## 2026-12-02: Three.js r177 renamed the ColorManagement conversion calls

- `ColorManagement.fromWorkingColorSpace(color, space)` became `workingToColorSpace`, and `toWorkingColorSpace` became `colorSpaceToWorking`. Both convert the colour in place and return it, as before.
- The 3D map's sky texture (`app/src/map3d/post.ts`) used the old name, so a Three.js update past r176 fails `tsc -b` in `app-build` (and `e2e-smoke` with it). The Dependabot bump to 0.187 (#240) failed for this reason alone.
- When a Three.js bump fails the build, check the release notes' renamed-API list first; `@types/three` tracks the same version and shows the new name.
