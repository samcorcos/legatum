## 2027-01-01: squashing with a reset to a moved master undid another agent's merged work (#4879)

- **What happened:** a branch was squashed with `git reset --soft origin/master` and one commit. `origin/master` had moved since the
  branch was last rebased, because every worktree shares it and any agent's `git fetch` updates it. The commit kept the
  branch's older files on the newer parent, so it recorded the removal of #4901 as the branch's own change.
- **Why nothing caught it:** every test passed, because #4901's tests were removed with it. Comparing the tree before and after the
  squash also passed: it shows that the files did not change, not that their parent is right.
- **How to avoid it:** squash onto `git merge-base origin/master HEAD`, or don't squash, since the merge does it. Then read
  `git diff origin/master...HEAD` for files and deleted lines you did not mean to change, before pushing.
