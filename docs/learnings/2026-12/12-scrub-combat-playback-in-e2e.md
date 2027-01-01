# Scrub a turn's combat playback frame by frame in e2e

Waiting for the next turn number in an e2e test misses the combat playback: it starts and finishes before the turn
number changes. To screenshot a given moment, wait for `getState().anim?.plan`, then for each time `t` set
`setState({ anim: { ...anim, start: performance.now() + 1e9, offset: t } })` (`observerAnimElapsedMs` returns `offset` until `start`),
advance the fake clock about 34 ms so a frame draws, and screenshot. Even then a sprite frame boundary can land one
step earlier or later between runs, so compare a range of times, not one frame. A save from an older rules version
won't load on master ("can't continue"): build the save's own `build` commit in a worktree to replay it.
