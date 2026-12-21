# The native phone screens' simplicity is the direction; mobile first; live feedback on native

Date: 2026-12-21. Decided by the maintainer after playing the native phone screens on TestFlight (Phase 2a, `plans/native-client.md`).

## Decision

- The native phone screens' simpler UI is the direction for the game's UI. The maintainer named one call to action
  that is always in the same place (bottom right) and one menu that pops up a few plain options. "It feels like our
  normal game UI is too complex."
- Work is mobile first: "fix all the menus, focus on mobile first". Each screen the native app gains (Phase 2b)
  follows the native pattern rather than copying the web's panels. The web and desktop follow later.
- Live game feedback (spoken notes while playing, #1888) is required in the native app. It is "an important way"
  the maintainer gives feedback on the mobile game. Notes reach the team the way the web's do: with the game's
  uploaded record. Native games are uploaded the same way.

## Why

Performance on the native screens was "massively better", in Lockdown Mode and in general, and the stripped-down
screens read more clearly than the web's. Spoken notes are the maintainer's main channel for feedback on mobile.
