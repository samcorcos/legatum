# iPhone test builds are cut automatically from master

**Date:** 2026-12-16

**Decision:** The iPhone test build workflow (`.github/workflows/ios-testflight.yml`) uploads to TestFlight without anyone starting it: on every merge to `master` that changes the phone interface (`app/src/mobile/`) or the shell (`mobile/`), and every night if anything under `app/`, `crates/` or `mobile/` changed in the last day. A manual run from `master` still works. Pull requests still build without signing or uploading.

**The maintainer's words:** "I thought that we had added all of the deployment stuff to GitHub so they could do the deployment itself, but it does not appear that that worked ... please fix it to make sure that when we make significant changes to mobile it gets pushed to a TestFlight build." (speech-to-text, lightly corrected)

**Why:** the workflow added on 2026-12-15 ran only by hand. It was run once, and the phone work merged after that (the phone-native shell, the phone HUD and production changes) reached the website but not TestFlight. A step someone has to remember is the same failure the workflow was built to remove.

**Why two triggers:** phone work does not all live in `app/src/mobile/` (two of the three phone changes merged since that one upload, pull requests 1991 and 1992, touched `app/src/ui/` and nothing in `app/src/mobile/`), and about 16 to 36 merges a day touch the app, too many to upload each one. The path trigger gets phone-shell work to testers within the hour; the nightly run catches the rest.

**What this changes in issue 1343:** increment 6 said signing secrets are used "only by manually dispatched builds from `master`". They are now used by any run on `master`: a merge, the nightly run or a manual run. What stays: only `master`, never a pull request, and the one job that reads the key still runs no repository or dependency code. What is given up: a person no longer chooses each upload, so whatever is merged to `master` reaches testers without a second step, as it already reaches the website.

**Issue/PR:** #2030 (refs #1343)
