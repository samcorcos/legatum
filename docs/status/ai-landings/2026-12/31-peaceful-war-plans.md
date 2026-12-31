**Hard checks army strength before choosing a new war (#4623, 2026-12-31).**

Fast and Live Hard now use the same peaceful strategy check when scoring plans and reviewing orders. Hard still considers ongoing wars, victory threats, Settler snipes, planned strikes and campaigns that need no march. Only the later review knows which attacks were actually ordered.

We compared `4d75be4daa` and `6a2e5a33ab` on six-player Hard games with random factions, seeds 2100001–2100006 and 2200401–2200406. Temporary counters recorded each declaration after diplomacy planning, before and after the strategy check and after units were ordered out of rival land. The fresh baseline differs from the original issue’s 565 cancellations in 889 choices.

| Declarations | Before | After |
|---|---:|---:|
| Chosen | 826 | 607 |
| Cancelled by the strategy check | 533 | 322 |
| Waiting for units to leave | 24 | 13 |
| Issued after both checks | 269 | 272 |

[Repeated cancellations and their causes](../../../learnings/2026-12/31-peaceful-war-plans.md) show why some plans still fail at the last check.

The full paired human benchmark passed. Hard stopped the Proxy 16/16 times and held or won 128/224 checkpoints in both builds. All recorded-game metrics matched. The Sparta Next Door and India vs Sparta scores fell by 12.5 and 3.1 points respectively without changing any checkpoint outcome. This measures fewer cancelled declarations. It does not show a win-rate gain.
