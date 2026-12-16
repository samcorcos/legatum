# A release step someone has to start does not get started

**Date:** 2026-12-16

The iPhone test build workflow shipped on 2026-12-15 as manual-only (`workflow_dispatch`). It was started once, right after its secrets were set. Three phone changes merged after it (the phone-native shell and two phone HUD changes, pull requests 2017, 1991 and 1992) and none reached TestFlight, and the maintainer assumed the workflow "did the deployment itself".

- The workflow had not failed: its run list showed one upload and nothing since. Check the run list before looking for a bug.
- "A workflow exists" reads as "it happens on its own". If a release path needs a person or an agent to start it, either give it a trigger or put the step in a checklist an agent runs. Here it got triggers (`docs/design/decisions/2026-12/16-iphone-test-builds-cut-automatically.md`).
- A path filter alone would have missed two of those three changes: phone work also lands in `app/src/ui/`. Hence the nightly run beside the path trigger.
