# The 3D map tests run on master every two hours (2026-12-31)

**Decision (#4908).** A push to `master` no longer runs the slow 3D map tests (`map-3d`). A scheduled run of `ci.yml` does, every two hours, on the newest commit. The maintainer had already agreed that these tests may run only on the pull requests they can affect, "plus regularly on `master`" (`31-test-what-a-change-can-affect.md`).

**Why:** they wait for the same five Macs as pull requests. In a replay of a busy period, a pull request's typical wait for a Mac falls from 19.8 to 14.8 minutes.

**How it works**

- The scheduled run covers everything merged since the last scheduled run that passed. If nothing or only notes were merged, it skips the tests. It still builds the two WASM packages, which takes no Mac. If it can't tell what changed, it runs them.
- After a failure it runs again every two hours until it passes.
- It also runs when merges have stopped, so the last merges are always tested. A merge never replaces it in the queue.
- It runs the other tests too. They still run after merges as before.
- `ci-ok` still fails if `map-3d` is skipped for any other reason.

**What it costs:** a fault in the 3D map that reaches `master` is found later. For the seven failures examined, the replay estimated 61 minutes more on average and 128 at most, before any extra wait for a Mac. A missed schedule can delay it further. From 26 December to 1 January no failure on `master` was shown to be a real fault that only these tests found there.

**Why two hours:** every hour saves about half as much in the busy period. Every four hours saves under a minute more and doubles the delay.
