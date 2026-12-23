# The open iPhone pull requests ship as one release

**Date:** 2026-12-23 (agreed by the user)

**Decision.**
- The open pull requests for the iPhone's native screens are merged into one release branch, each as its own merge so that it can be backed out alone, and go to TestFlight together.
- Before it, only what spoils a game is fixed. Polish waits.
- Somebody looks at the screenshots before the release merges. The user then plays it on TestFlight.
- The title screen, the map's motion and the end of the game come after the native screens are the default. The web and desktop come last.

**Why.**
- Each pull request needed its own Mac build, and they waited for each other. One release is built once.
- The screens are judged best by playing a whole game with all of them.
