**Hard peacetime city guards (#3890, 2026-12-28).**

When a peaceful neighbour could attack, Hard keeps incoming garrisons that can reach empty threatened cities this turn, then fills the remaining centres before recruiting nearby guards. It counts guards already staying beside each city, leaves two spaces for purchases and keeps Scouts, campaign musters and paired settler escorts out of optional ring duty (`hard_defense.rs::stage_supported_defence`). [Regression tests and tradeoffs](../../../learnings/2026-12/28-peacetime-city-guards.md).
