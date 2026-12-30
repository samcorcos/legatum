## 2026-12-30: Keeping approvals across merges of master would save almost no reviews

- **Question (#4323):** verdicts name one commit, so should an approval stay valid when only master moved?
- **Test:** the 300 most recently updated pull requests, and every case where a commit with a peer PASS was followed by a review of another commit (110). For each, `git merge-tree --write-tree <merge base of the new head> <approved head>` rebuilt the automatic merge, and its files were compared with the new head's.
- **Result:** the files were identical in 1 of 110. In 7 more, only the rules number and files of the kinds refreshed with it differed (mostly removed by #4270). In 3 more, the AI status page was the only other difference (removed by #4322). In 39, master had not been merged and the author had edited the branch. The other 60 merged master and also had edits elsewhere, either to resolve conflicts or to change the work.
- **Those reviews matter:** 13 of the 60 did not end in a peer PASS.
- **Why so few:** `docs/ops/multi-agent.md` already says not to merge master without a reason, so a merge almost always comes with edits.
- **Do instead:** remove the shared line that causes the conflict. A verdict rule treats the symptom and weakens the gate.
