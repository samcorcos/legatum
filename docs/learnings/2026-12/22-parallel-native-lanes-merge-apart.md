# Two native lanes touching the same shared files: place additions apart and check with merge-tree

**Date:** 2026-12-22. **Pull requests:** #2559 (Gold to a teammate, Age cards), #2566 (Supply).

Every native screen adds a little to the same shared files: `crates/native/src/session.rs` (the module line, a
`Snapshot` field, a session field and its two constructors, `close_page`), `GameView.swift`, `NativeSnapshot.swift`,
`crates/wasm/src/client.rs` and `app/src/client.wasm.test.ts`. Two lanes that each append "after the last one" add
their lines at the same spot, so whichever pull request merges second conflicts.

- **Git conflicts on adjacent hunks.** Two additions with no unchanged line between them conflict even when both are
  pure insertions. Anchor each lane's lines at a different existing line, with at least one unchanged line between
  them and the other lane's.
- **rustfmt moves `pub use` lines next to the other `use` lines.** A second `pub use names::{...}` written a few lines
  away ends up next to the other lane's edited `pub use` line, and the two conflict again. The fix that holds is a
  `pub use` at the end of the module, where rustfmt leaves it.
- **Check before pushing.** `git merge-tree --write-tree HEAD <other-branch>` reports conflicts without touching the
  worktree. Run it against the sibling lane's branch after merging master into both.
