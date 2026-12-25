# Isolated Mongol movement counterfactual

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

Refs #467; follows the bounded diagnosis in #471. This experiment uses a game played as the Mongols and changes only Cavalry 215's order at T142. It does not change gameplay behavior or establish a win-rate improvement.

## Method

Use the compatible engine at `320eb401`, the hash-verified T142 state and the original warmed opponent memory. The earlier full replay matched 162/162 state hashes and 730/730 rival strategic seat-turns. Recreate Hard from the seat's own `PlayerView`; the resulting bundle contains 23 orders and reproduces `focus_fire → dedupe_first_steps → SkipUnit` for 215.

Replace only 215's order, at its original index. The probe asserts that every other Hard order remains identical. Keep all opposing orders and the original dice state fixed. Validate the complete seat bundle, then resolve exactly one turn through the real engine. This is neither a replay of the full recorded Mongol bundle nor a long continuation.

A temporary diagnostic at entry to `dedupe_first_steps` captures the proposed order before movement reconciliation. It changes no order or state. Outputs and private replay inputs stay outside Git. The source probe is included here; its output is private diagnostic material, not a publishable fixture.

## Result

| Replacement for 215 | Validation errors | 215 attacks | 215 end position / HP | All own battle events |
| --- | ---: | ---: | --- | ---: |
| Final Skip | 0 | 0 | (13,14) / 100 | 4 |
| Pre-dedupe Move to (14,13) | 0 | 1 | (13,14) / 82 | 5 |
| Explicit path toward (16,13) | 0 | 1 | (15,13) / 78 | 5 |

The logging-only instrumented planner emits final Hard orders **byte-identical** to the unmodified baseline. The captured pre-dedupe order is a normal `MoveUnit` toward (14,13), not the explicit path toward the city. Restoring it attacks a barbarian Musketman for 49 damage, receives 18, and remains at (13,14). This is a different target and tactical action from the explicit city attack.

Both restored moves alter unit 214's arrival from (14,14) to (13,15), although its submitted order is fixed. With the pre-dedupe move, unit 72 ends at the same position with 91 HP rather than 87. Thus even the original move's extra battle event cannot be treated as an independent gain: it overlaps another friendly unit's target and changes joint resolution.

## What the explicit path establishes

The explicit path goes through (14,14), (15,13), toward the enemy city at (16,13). In the fixed-Hard bundle it produces an attack dealing 37 damage and receiving 22 damage, with 215 ending at (15,13), 78 HP. Final Skip leaves it at (13,14), 100 HP. The complete seat bundle validates without errors in both arms.

That attack is **not free of traffic effects**. Cavalry 214, whose unchanged order targets (14,13), ends at (13,15) instead of (14,14). EarlyTank 72 reaches the same (14,13) but ends at 86 HP rather than 87. Identical submitted orders do not imply identical downstream resolution: routes, timing and combat randomness can change after the one substituted order. No other own military unit's end position or HP changes in either observed comparison.

The earlier report's uncertainty is now narrower: the explicit path does work alongside the other Hard orders, but it alters another unit's arrival. Engine order legality is not proof that bypassing the planner's traffic safeguard preserves coordinated movement. The original rejection cannot be called a bug merely because either alternative adds an attack. The result supports investigating priority-aware joint replanning, not bypassing reconciliation.

## Recommendation

ChatGPT recommends retaining movement-conflict protection. A follow-up should search an own-view alternative route or target that preserves higher-priority friendly arrivals and any assault group, then compare its combat/position value against Skip. If no such alternative exists, keeping the skip may be correct. Test both a feasible reroute and a genuinely blocked formation; do not introduce a general “undo dedupe” rule.

These are one-state, one-dice-stream results. There is no completed-game or held-out-map evidence here, no statistical estimate, and no claim of a net tactical or win-rate gain. #467 remains open for a justified planner improvement.

## Reproduction and privacy

`probe.rs` accepts `STATE MEMORY TAPE OUT [PRE_DEDUPE_ORDERS]`. It is deliberately a case probe (seat 0, unit 215), not a production tool. Compile against the compatible baseline's `legatum_ai`, `legatum_core`, `legatum_wasm` and `serde_json` libraries with the matching Rust toolchain; use a separate output/target directory. First run without the last argument to capture the unchanged Hard bundle. Capture the pre-reconciliation bundle using a logging-only diagnostic at entry to `movement.rs::dedupe_first_steps`, and verify that instrumentation leaves final Hard orders byte-identical. Rerun with that captured bundle as the final argument.

The probe uses only 215's order from that pre-reconciliation bundle, and only 215's explicit-path order from the recording. It holds the rest of Hard's bundle fixed in all three arms. Keep generated JSON outside the repository: it includes raw orders and per-unit state. Only the anonymous derived results above are public.
