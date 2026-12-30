# 30 December 2026 — Verify rules renumbering separately (#4244)

Keep numeric versions in scenarios and current test saves so the scenario gate and real save readers keep checking them. Change the number in a separate commit and compare its decoded contents against the previous commit. Record the explanation once in the rules reference. The existing Rust comments describe past versions.

A marker assigned at merge would require changes to the merge process. A fixture sentinel would require a new scenario gate and reader behaviour. Keep exact-commit review and the existing save format.
