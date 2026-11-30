## 2026-11-29: Queued films must own Skip regardless of listener order

- Real R2 playback exposed a queue bug hidden by the earlier unavailable-media runs: after the first unit film ended and Continue advanced, Escape skipped the next film and dismissed its held card.
- The parent celebration capture listener can be registered before a subsequent film's listener. Stopping propagation inside the film is then too late to stop the parent from consuming the card.
- The parent now explicitly defers while a film or settling guard is present. Repeated Escape/Return cannot consume later cards; pointer Continue remains immediately available.
- Regression coverage includes a deliberately late-mounted film, queued real-media decode/skip at desktop/laptop/phone sizes, and focus/keyboard navigation for historical source links. A passing first-film test alone does not establish queue safety.

- React StrictMode replays mount effect cleanup. Do not clear store-owned pending introductions in a component unmount cleanup: reset them at load/exit transitions instead, and let new games explicitly assign them. A first-turn save/load regression must confirm that the opening does not leak into loaded games.
