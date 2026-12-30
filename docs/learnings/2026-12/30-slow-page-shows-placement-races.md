# A placement chosen once can be wrong after the map moves (2026-12-30, #4232)

- The advisor's card chose once per layout whether to shrink to the strip at the dock's foot. On a slow page the map began
  to move after that choice, and the full card then stayed over the open city panel. It now chooses again once the map
  rests, if the card covers a panel (`Advisor.tsx`, `pushed`).
- The full-size test passed on GitHub's runners and failed on a busy computer, which looked like a fault in the pull
  request being tested. Before blaming a branch for a failure like this, run the same test several times on a build
  without the branch.
