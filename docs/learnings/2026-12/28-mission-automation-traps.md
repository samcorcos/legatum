# Mission automation: six ways a city's "next item" went wrong

2026-12-28 · [Issue #3520](https://github.com/samcorcos/legatum/issues/3520)

An independent review of the missions redesign reproduced these. The tests are in `crates/core/src/missions/tests/review.rs`.

- **Advice has to use the viewer's sight all the way down.** The deed list was limited to what the empire sees, but the recommended build beside it read the true board, so a hidden unit on a road changed it. Imported resources come by road too. Anything in a `PlayerView` or in order validation passes `sight`; None is for turn resolution.
- **`count` runs at the end of the turn, but cities choose their next build in the middle of it.** A choice made then must add this turn's events itself (`auto::next_item`'s `news`), or the city trains one unit too many. After `count` those events must not be added again, so `missions::update` collects what it starts in a list of its own.
- **What a city is making at the end of a turn is not what it did that turn.** A finished build hands over to a project that has not run yet. `note_projects` records the project when yields are fixed.
- **A queue holds the same item more than once.** Remove one copy, never filter out all equal items.
- **"Nothing left to do" is a trap for anything unique.** A wonder's mission can begin only where the wonder stands, so refusing a finished city closed it for good.
- **A record tied to an unknown city must not be given a known one.** AI search put a rival's lost mission in the first city it saw, and the next turn gave the VP back. This was real.
