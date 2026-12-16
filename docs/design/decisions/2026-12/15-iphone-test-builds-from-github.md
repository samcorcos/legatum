# iPhone test builds are cut on GitHub from a checked-in shell

**Date:** 2026-12-15

**Decision:** The iPhone app shell lives in the repository (`mobile/`: Capacitor 8, Swift packages) and test builds reach TestFlight through a workflow run by hand from `master` (`.github/workflows/ios-testflight.yml`), not from the maintainer's Mac. The App Store Connect key is read by one job that runs no repository or dependency code. Signing is automatic with that key (Apple keeps the distribution certificate), so no certificate or provisioning profile is stored as a secret.

**Why:** The shell built on 2026-12-11 existed only on the Mac, so phone changes merged since then reached the website but not testers' phones, and no agent or CI run could make a build. The maintainer asked for a way to push builds without the Mac. Manual dispatch from `master` only is the rule issue 1343 already set for signing secrets (increment 6).

**Not decided here:** whether Legatum ships as a store app, pricing, the co-op version policy for installed apps and streaming music instead of bundling it. Those stay with issue 1343.

**Changed 2026-12-16:** builds are also cut automatically from `master`: `16-iphone-test-builds-cut-automatically.md`.

**Issue/PR:** #1968 (refs #1343)
