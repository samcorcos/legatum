# Research takeover

- Sam requested one full-screen tree with clearer decisions, readable benefits and numbered research order. Browsing and committing are separate; future-path previews must never look already queued.
- Native buttons on the research tree need `data-enter-activates`: the global overlay key handler otherwise consumes Return to dismiss the screen before the button handles it.
- Keep completed-tree Science conversion and faction-skipped technologies when removing the alternative era view. Pointer-opened panels restore map focus; keyboard-opened panels restore their opener.
- Old era-view and queue-strip E2E suites are replaced by `research-tree.spec.ts`, with the all-era benefit ledger and hovercard suites adapted to the selected-tech inspector.
