# The iPhone app shell can be made and kept up without a Mac (2026-12-15)

Found while checking the shell into the repository (`mobile/`, issue 1968).

- **`npx cap add ios` runs on Linux.** With Capacitor 8 it writes a Swift-package Xcode project (no CocoaPods, no
  Xcode needed to generate it), so a cloud container can create and update the shell. Only building and signing
  need a Mac, and GitHub's `macos-26` runners do that for free on a public repository.
- **Capacitor 9's command line needs Node 24.** The repository is on Node 22 (`.nvmrc`), so the shell is pinned
  to Capacitor 8 (Node 22, iOS 15). Moving to 9 means moving Node first.
- **The bundle id goes in the project file, not on the `xcodebuild` command line.** A command-line build setting
  applies to every target, Swift packages included. The workflow rewrites `PRODUCT_BUNDLE_IDENTIFIER` in
  `project.pbxproj` instead.
- **`tools/design/app-icon/build.mjs` rewrites every icon with new bytes** when it runs under a different
  Chromium, though the pictures look the same. After adding an output, restore the others (`git checkout --
  app/public`) so the diff holds only the new file.
- **An unsigned archive needs no secrets**, so the build check can run on pull requests, forks included, and
  the job that signs can be a separate one that runs nothing from the repository. Signing an unsigned archive at
  export with Apple's cloud-managed certificate is unproven here until the first manual run from `master`.
- **The shell that existed only on the Mac was a cost.** Phone fixes merged for four days and none reached
  TestFlight, and nobody could tell from the repository which build testers had.
