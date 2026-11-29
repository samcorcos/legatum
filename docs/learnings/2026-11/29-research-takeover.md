# Research takeover

- Sam requested one full-screen tree with clearer decisions, readable benefits and numbered research order. Browsing and committing are separate; future-path previews must never look already queued.
- Native buttons on the research tree need `data-enter-activates`: the global overlay key handler otherwise consumes Return to dismiss the screen before the button handles it.
- Keep completed-tree Science conversion and faction-skipped technologies when removing the alternative era view. Pointer-opened panels restore map focus; keyboard-opened panels restore their opener.
- Old era-view and queue-strip E2E suites are replaced by `research-tree.spec.ts`, with the all-era benefit ledger and hovercard suites adapted to the selected-tech inspector.

- Follow-up: Sam approved real prerequisite branches with the rolling two-era foundation rule (#441). The app consumes core-exported `prerequisites`, `missing_prerequisites`, `foundation_era`, and `missing_foundations`; never copy a production prerequisite table into the client.
- Queue previews must use the actual unsent queue. A core path containing the saved queue prefix becomes stale after local removal/reorder and can restore unwanted items. The cloud owner agreed to generic client traversal over exported requirements and Rust validation at submission; no saved-prefix `queue_path` field.
- Browser `research-branches.spec.ts` injects the pending contract and stubs validation solely to review the UI before serialized engine integration. It is not an engine or balance test. Keep the unchanged strict-gate projection for metadata-absent views until the coordinated core update; engine integration remains blocked behind #540/#553.
- Use separate vertical tracks for dependency lines: shared gutters can falsely suggest that unrelated nodes are connected. Capture the enabled primary after its short color transition when switching from a queued selection.
