# A line clamp slices a single word that is too wide

Date: 2026-12-22 (`app/src/desktop/desktop.css`, `.d-chip`, issue 2475).

- Going from one line with an ellipsis to `-webkit-line-clamp: 2` fixed "Answer o…" but broke one-word names. In a
  shrinking row, a chip beside a long neighbour is squeezed below its only word, and the clamp cuts that word mid-letter
  with no ellipsis ("Constantino" for Constantinople at 1000x600).
- Give the shrinking box `min-width: min-content`. It then stops at its longest word, and the names that can wrap give up
  the space.
- Test such a row with a one-word name beside two-word ones, not only with labels that wrap.
