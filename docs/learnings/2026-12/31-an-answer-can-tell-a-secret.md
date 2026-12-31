## 2026-12-31: a yes or no can tell a rival what an empire earns (#4758)

A Peace can ask for Gold each turn. The first version refused terms the loser could not pay from its income. The amount never appeared on screen, but the winner could find it: ask for 5, then 4, then 3, and see where the refusal stops. The peace table asks the AI again on every change, so it takes seconds.

The same leak is in an AI's answer, a limit on an input box, a "they can't afford it" message, a forecast of your own income and the terms an imposed Peace is cut down to. The fix was to let only the payer's own offers look at its income. Everyone else gets the public limit, and a payment that can't be met simply falls short when it is due.

When a rule depends on something a rival may not see, go through every place that answers a question about it, not only the places that print it. A test for this compares two games that differ only in the hidden number: everything the rival is sent, and every answer it can ask for, must be the same (`limited_wars_tests/reparations.rs`, `ai/src/payment_tests.rs`).
