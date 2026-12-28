# A green pull request can still break master: CI tested it against an older one (2026-12-28, #3522)

Missions (#3522) changed the shape of a mission tree. While its CI ran, the command bar's named things (#3690) landed on
master, reading the old shape. The files differ, so there was no conflict, auto-merge went through on a green run, and
the app on master no longer compiled. The preview build after the merge found it.

**Do this:** when a branch renames or reshapes something shared and master moved during its CI, merge master locally
before it lands and run `npx tsc --noEmit` in `app/` and `cargo check` (under a minute, no push needed). After such a
merge, check that master itself still builds.
