# 2026-12-28: When a goal gets cheaper, check its prize again

Mission trees (#3520). Every deed was cut by about 30%, but the prizes stayed. Seven missions that asked for Gold then paid more Gold than they took, so doing them was free. The cost tests passed, because they look at the deeds and the prize separately.

- A mission that asks for `Gift` or `Treasury` may not give Gold (`missions/tests.rs`).
- Before adding a fighting deed (`Repel`, `Raid`) to one of a pair, look at the other: if that needs a wonder or a war, a peaceful empire is locked out of the next Age. The `always_open` test catches it.
- Gold sent as a gift comes back the same way, so a total that only goes up can be filled by two rivals swapping it. Count the net for each team.
